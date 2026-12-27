//! The window of the launcher.
//!
//! The player chooses the folder of the game, the launcher checks the copy,
//! translates it, builds it and starts it. Nothing of the game is shipped:
//! the copy is read where the player has it.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;

use eframe::egui;

use crate::config;
use crate::copy;
use crate::game_menu;
use crate::i18n;
use crate::setup;
use crate::toolchain;

/// The original Trivarda artwork used in the README and launcher.
const TRIVARDA_LOGO: &[u8] = include_bytes!("../../../assets/branding/trivarda.png");
const START_BRAND_TIME: std::time::Duration = std::time::Duration::from_millis(1200);

fn logo_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let image = eframe::icon_data::from_png_bytes(TRIVARDA_LOGO).ok()?;
    let size = [image.width as usize, image.height as usize];
    let pixels = egui::ColorImage::from_rgba_unmultiplied(size, &image.rgba);
    Some(ctx.load_texture("trivarda-logo", pixels, egui::TextureOptions::LINEAR))
}

fn show_logo(ui: &mut egui::Ui, logo: &egui::TextureHandle, max: egui::Vec2) {
    let size = logo.size_vec2();
    let scale = (max.x / size.x).min(max.y / size.y);
    ui.image((logo.id(), size * scale));
}

// The colours of the window: earth, brass and parchment.
const EARTH: egui::Color32 = egui::Color32::from_rgb(0x1d, 0x19, 0x17);
const PANEL: egui::Color32 = egui::Color32::from_rgb(0x30, 0x26, 0x21);
const EDGE: egui::Color32 = egui::Color32::from_rgb(0x86, 0x70, 0x5e);
const GOLD: egui::Color32 = egui::Color32::from_rgb(0xe9, 0xab, 0x60);
const GOLD_LIGHT: egui::Color32 = egui::Color32::from_rgb(0xff, 0xcf, 0x8c);
const PARCHMENT: egui::Color32 = egui::Color32::from_rgb(0xfb, 0xef, 0xdc);
const DARK: egui::Color32 = egui::Color32::from_rgb(0x24, 0x17, 0x0d);
const DARKEST: egui::Color32 = egui::Color32::from_rgb(0x14, 0x11, 0x10);
const MUTED: egui::Color32 = egui::Color32::from_rgb(0xc8, 0xb8, 0xa7);
const HOVER: egui::Color32 = egui::Color32::from_rgb(0x4d, 0x39, 0x2b);
const SELECTED: egui::Color32 = egui::Color32::from_rgb(0x69, 0x47, 0x2f);

/// The little tab in the corner that holds the buttons of the launcher.
///
/// The tab is small and it opens the buttons: the picture of the game is
/// not covered until the player asks for the buttons. The corner is on
/// the right, because the column of the buttons of the menu of the game
/// is on the left and it must stay clear.
fn corner_tab(screen: egui::Rect) -> egui::Rect {
    egui::Rect::from_min_size(
        egui::pos2(screen.right() - 30.0, screen.top() + 6.0),
        egui::vec2(24.0, 24.0),
    )
}

/// The languages of the game: the name the runtime knows and the key of
/// the word for the player.
const GAME_LANGUAGES: [(&str, &str); 7] = [
    ("auto", "lang_auto"),
    ("English", "lang_english"),
    ("German", "lang_german"),
    ("French", "lang_french"),
    ("Italian", "lang_italian"),
    ("Spanish", "lang_spanish"),
    ("Polish", "lang_polish"),
];
/// The height of the toolbar of the window when the game is in a window.
const TOOLBAR_HEIGHT: f32 = 48.0;
/// The margin of the picture of the game in the window, on every side.
const PICTURE_MARGIN: f32 = 8.0;
/// The modes of the screen of the game: the mode the game starts with and
/// the key of the word for the player.
const GAME_RESOLUTIONS: [(&str, &str); 4] = [
    ("auto", "resolution_auto"),
    ("640x480", "resolution_640x480"),
    ("800x600", "resolution_800x600"),
    ("1024x768", "resolution_1024x768"),
];
/// What the work in the background sends to the window.
enum Message {
    Log(String),
    Phase(setup::Phase),
    Done(String),
}

/// The game that runs, and the picture it draws.
struct Game {
    /// The program of the translated game.
    child: std::process::Child,
    /// The picture of the screen of the game.
    texture: Option<egui::TextureHandle>,
    /// How wide and how high the picture is.
    size: (usize, usize),
    /// The timestamp and size of the frame file last read.
    frame_seen: Option<(std::time::SystemTime, u64)>,
    /// Shared-memory frame slot shared with the guest process.
    frame_shm: Option<s3_runtime::frame_shm::FrameShm>,
    /// Last published sequence number read from `frame_shm`.
    frame_seq: u64,
    /// Reusable buffer holding the latest raw frame copied from `frame_shm`.
    frame_buf: Vec<u8>,
    /// The free place of the menu of the game, in the pixels of the game.
    menu_slot: Option<egui::Rect>,
    /// When the game was started, to catch the game that never draws.
    started: std::time::Instant,
    /// True when the launcher already said the game draws nothing.
    no_frame_warned: bool,
    /// The size of the picture of the game the last time the window was
    /// fitted to it: the game can change the mode while it runs.
    applied_size: Option<(usize, usize)>,
    /// Where the mouse was the last time.
    mouse: (i32, i32),
    mouse_down: [bool; 3],
    keys_down: [bool; 256],
}

/// The file where the guest writes the picture of the screen.
fn frame_path(data_dir: &Path) -> PathBuf {
    data_dir.join("frame.raw")
}

/// The file where the launcher writes what the player does.
fn input_path(data_dir: &Path) -> PathBuf {
    data_dir.join("input.txt")
}

/// Reads the picture of the screen of the game and makes a texture of it.
///
/// The picture is written by the guest: a width, a height, a mode and then
/// the pixels: mode 2 is RGB565 little endian (two bytes each), mode 3 is
/// RGB bytes (three bytes each).
fn decode_frame_pixels(
    width: usize,
    height: usize,
    mode: usize,
    pixels: &[u8],
) -> Option<egui::ColorImage> {
    if width == 0 || height == 0 {
        return None;
    }
    let count = width.checked_mul(height)?;
    let mut image = egui::ColorImage::new([width, height], egui::Color32::BLACK);
    match mode {
        2 => {
            if pixels.len() < count * 2 {
                return None;
            }
            for (pixel, chunk) in image
                .pixels
                .iter_mut()
                .zip(pixels[..count * 2].chunks_exact(2))
            {
                let value = u16::from_le_bytes([chunk[0], chunk[1]]) as u32;
                let r = ((value >> 11) & 0x1F) as u8;
                let g = ((value >> 5) & 0x3F) as u8;
                let b = (value & 0x1F) as u8;
                *pixel = egui::Color32::from_rgb(
                    (r << 3) | (r >> 2),
                    (g << 2) | (g >> 4),
                    (b << 3) | (b >> 2),
                );
            }
        }
        3 => {
            if pixels.len() < count * 3 {
                return None;
            }
            for (pixel, chunk) in image
                .pixels
                .iter_mut()
                .zip(pixels[..count * 3].chunks_exact(3))
            {
                *pixel = egui::Color32::from_rgb(chunk[0], chunk[1], chunk[2]);
            }
        }
        _ => return None,
    }
    Some(image)
}

fn load_frame(data_dir: &Path) -> Option<(egui::ColorImage, (usize, usize))> {
    let data = std::fs::read(frame_path(data_dir)).ok()?;
    if data.len() < 12 {
        return None;
    }
    let width = u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize;
    let height = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize;
    let mode = u32::from_le_bytes([data[8], data[9], data[10], data[11]]) as usize;
    let image = decode_frame_pixels(width, height, mode, &data[12..])?;
    Some((image, (width, height)))
}

/// The stamp of the frame file, to skip reading it when the guest did not
/// draw a new one.
fn frame_stamp(data_dir: &Path) -> Option<(std::time::SystemTime, u64)> {
    let metadata = std::fs::metadata(frame_path(data_dir)).ok()?;
    Some((metadata.modified().ok()?, metadata.len()))
}

/// Convert a window-space click to guest pixels, including letterbox and DPI scaling.
fn mouse_command(pressed: bool, number: usize, pos: egui::Pos2, rect: egui::Rect, size: (usize, usize)) -> String {
    let relative = pos - rect.min;
    let x = (relative.x * size.0 as f32 / rect.width()).floor() as i32;
    let y = (relative.y * size.1 as f32 / rect.height()).floor() as i32;
    let x = x.clamp(0, size.0 as i32 - 1);
    let y = y.clamp(0, size.1 as i32 - 1);
    let action = if pressed { "d" } else { "u" };
    format!("{action} {number} {x} {y}\n")
}

/// The rectangle of the game picture inside an area.
/// `stretch` fills the entire area for widescreen monitors; `fit` and
/// `original` preserve the aspect ratio (fullscreen upgrades `original`).
fn game_rect(
    area: egui::Rect,
    size: (usize, usize),
    mode: &str,
    fullscreen: bool,
) -> (egui::Rect, f32) {
    if size.0 == 0 || size.1 == 0 || area.width() <= 0.0 || area.height() <= 0.0 {
        return (area, 1.0);
    }
    if mode == "stretch" {
        let scale = (area.width() / size.0 as f32).max(0.0001);
        return (area, scale);
    }
    let fit = (area.width() / size.0 as f32).min(area.height() / size.1 as f32);
    let scale = if fullscreen || mode == "fit" { fit } else { fit.min(1.0) };
    let rect = egui::Rect::from_center_size(
        area.center(),
        egui::vec2(size.0 as f32 * scale, size.1 as f32 * scale),
    );
    (rect, scale.max(0.0001))
}

#[cfg(test)]
fn send_game_button(
    game: egui::Rect, options: egui::Rect, options_open: bool,
    position: egui::Pos2, pressed: bool, already_down: bool,
) -> bool {
    send_game_button_in(game, &[options], options_open, position, pressed, already_down)
}

fn send_game_button_in(
    game: egui::Rect, controls: &[egui::Rect], options_open: bool,
    position: egui::Pos2, pressed: bool, already_down: bool,
) -> bool {
    if pressed {
        !options_open
            && game.contains(position)
            && !controls.iter().any(|control| control.contains(position))
    } else {
        already_down
    }
}

/// The code of a key of Windows, so the game understands it.
fn virtual_key(key: egui::Key) -> Option<u32> {
    use egui::Key::*;
    Some(match key {
        ArrowLeft => 0x25,
        ArrowUp => 0x26,
        ArrowRight => 0x27,
        ArrowDown => 0x28,
        Enter => 0x0D,
        Escape => 0x1B,
        Tab => 0x09,
        Backspace => 0x08,
        Space => 0x20,
        Delete => 0x2E,
        Home => 0x24,
        End => 0x23,
        PageUp => 0x21,
        PageDown => 0x22,
        A => 0x41,
        B => 0x42,
        C => 0x43,
        D => 0x44,
        E => 0x45,
        F => 0x46,
        G => 0x47,
        H => 0x48,
        I => 0x49,
        J => 0x4A,
        K => 0x4B,
        L => 0x4C,
        M => 0x4D,
        N => 0x4E,
        O => 0x4F,
        P => 0x50,
        Q => 0x51,
        R => 0x52,
        S => 0x53,
        T => 0x54,
        U => 0x55,
        V => 0x56,
        W => 0x57,
        X => 0x58,
        Y => 0x59,
        Z => 0x5A,
        Num0 => 0x30,
        Num1 => 0x31,
        Num2 => 0x32,
        Num3 => 0x33,
        Num4 => 0x34,
        Num5 => 0x35,
        Num6 => 0x36,
        Num7 => 0x37,
        Num8 => 0x38,
        Num9 => 0x39,
        F1 => 0x70,
        F2 => 0x71,
        F3 => 0x72,
        F4 => 0x73,
        F5 => 0x74,
        F6 => 0x75,
        F7 => 0x76,
        F8 => 0x77,
        F9 => 0x78,
        F10 => 0x79,
        F11 => 0x7A,
        F12 => 0x7B,
        _ => return None,
    })
}

fn key_name(key: egui::Key) -> Option<&'static str> {
    use egui::Key::*;
    Some(match key {
        ArrowLeft => "ArrowLeft",
        ArrowUp => "ArrowUp",
        ArrowRight => "ArrowRight",
        ArrowDown => "ArrowDown",
        Enter => "Enter",
        Escape => "Escape",
        Tab => "Tab",
        Backspace => "Backspace",
        Space => "Space",
        Delete => "Delete",
        Home => "Home",
        End => "End",
        PageUp => "PageUp",
        PageDown => "PageDown",
        A => "A", B => "B", C => "C", D => "D", E => "E", F => "F", G => "G",
        H => "H", I => "I", J => "J", K => "K", L => "L", M => "M", N => "N",
        O => "O", P => "P", Q => "Q", R => "R", S => "S", T => "T", U => "U",
        V => "V", W => "W", X => "X", Y => "Y", Z => "Z",
        Num0 => "Num0", Num1 => "Num1", Num2 => "Num2", Num3 => "Num3", Num4 => "Num4",
        Num5 => "Num5", Num6 => "Num6", Num7 => "Num7", Num8 => "Num8", Num9 => "Num9",
        F1 => "F1", F2 => "F2", F3 => "F3", F4 => "F4", F5 => "F5", F6 => "F6",
        F7 => "F7", F8 => "F8", F9 => "F9", F10 => "F10", F11 => "F11", F12 => "F12",
        _ => return None,
    })
}

fn name_to_vk(name: &str) -> Option<u32> {
    Some(match name {
        "ArrowLeft" => 0x25,
        "ArrowUp" => 0x26,
        "ArrowRight" => 0x27,
        "ArrowDown" => 0x28,
        "Enter" => 0x0D,
        "Escape" => 0x1B,
        "Tab" => 0x09,
        "Backspace" => 0x08,
        "Space" => 0x20,
        "Delete" => 0x2E,
        "Home" => 0x24,
        "End" => 0x23,
        "PageUp" => 0x21,
        "PageDown" => 0x22,
        "A" => 0x41, "B" => 0x42, "C" => 0x43, "D" => 0x44, "E" => 0x45, "F" => 0x46, "G" => 0x47,
        "H" => 0x48, "I" => 0x49, "J" => 0x4A, "K" => 0x4B, "L" => 0x4C, "M" => 0x4D, "N" => 0x4E,
        "O" => 0x4F, "P" => 0x50, "Q" => 0x51, "R" => 0x52, "S" => 0x53, "T" => 0x54, "U" => 0x55,
        "V" => 0x56, "W" => 0x57, "X" => 0x58, "Y" => 0x59, "Z" => 0x5A,
        "Num0" => 0x30, "Num1" => 0x31, "Num2" => 0x32, "Num3" => 0x33, "Num4" => 0x34,
        "Num5" => 0x35, "Num6" => 0x36, "Num7" => 0x37, "Num8" => 0x38, "Num9" => 0x39,
        "F1" => 0x70, "F2" => 0x71, "F3" => 0x72, "F4" => 0x73, "F5" => 0x74, "F6" => 0x75,
        "F7" => 0x76, "F8" => 0x77, "F9" => 0x78, "F10" => 0x79, "F11" => 0x7A, "F12" => 0x7B,
        "Pause" => 0x13,
        _ => return None,
    })
}

fn remap_key(key: egui::Key, controls: &std::collections::BTreeMap<String, String>) -> Option<u32> {
    if let Some(name) = key_name(key) {
        if let Some(mapped) = controls.get(name) {
            return name_to_vk(mapped);
        }
    }
    virtual_key(key)
}

const BINDABLE_TARGETS: &[(&str, &str)] = &[
    ("bind_cam_up", "ArrowUp"),
    ("bind_cam_down", "ArrowDown"),
    ("bind_cam_left", "ArrowLeft"),
    ("bind_cam_right", "ArrowRight"),
    ("bind_pause", "Pause"),
    ("bind_menu", "Escape"),
];

/// The window.
pub struct Launcher {
    folder: String,
    language: String,
    log: String,
    status: String,
    busy: bool,
    need_toolchain: bool,
    building_since: Option<std::time::Instant>,
    setup_phase: Option<setup::Phase>,
    picker: Option<Picker>,
    receiver: Option<Receiver<Message>>,
    sender: Sender<Message>,
    data_dir: PathBuf,
    settings: config::Settings,
    /// The game that runs, when there is one.
    game: Option<Game>,
    game_options: bool,
    fullscreen: bool,
    /// The buttons of the launcher are open: the pointer is on the tab of
    /// the corner or on the buttons themselves.
    controls_open: bool,
    /// Where the buttons of the launcher were drawn the last time.
    controls_rect: egui::Rect,
    gamepad: crate::gamepad::Gamepad,
    rebinding_target: Option<&'static str>,
    logo: Option<egui::TextureHandle>,
}

/// The little browser of the folders, inside the window.
struct Picker {
    dir: PathBuf,
    entries: Vec<PathBuf>,
    error: String,
}

impl Picker {
    fn new(start: &Path) -> Picker {
        let mut picker = Picker {
            dir: start.to_path_buf(),
            entries: Vec::new(),
            error: String::new(),
        };
        if !picker.dir.is_dir() {
            picker.dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        }
        picker.refresh();
        picker
    }

    fn refresh(&mut self) {
        self.entries.clear();
        self.error.clear();
        match std::fs::read_dir(&self.dir) {
            Ok(entries) => {
                let mut folders: Vec<PathBuf> = entries
                    .flatten()
                    .map(|entry| entry.path())
                    .filter(|path| path.is_dir())
                    .collect();
                folders.sort();
                self.entries = folders;
            }
            Err(error) => self.error = error.to_string(),
        }
    }
}

/// The look of the window: earth, brass and parchment.
fn theme(ctx: &egui::Context) {
    // The colours of the launcher, from scratch: the game wears its own
    // colours and they must not stay in the window of the launcher.
    let mut visuals = egui::Visuals::light();
    visuals.override_text_color = None;
    visuals.panel_fill = EARTH;
    visuals.window_fill = PANEL;
    visuals.window_stroke = egui::Stroke::new(1.0, EDGE);
    visuals.extreme_bg_color = DARKEST;
    visuals.faint_bg_color = PANEL;
    visuals.hyperlink_color = GOLD_LIGHT;
    visuals.selection.bg_fill = SELECTED;
    visuals.selection.stroke = egui::Stroke::new(1.0, GOLD_LIGHT);
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, EDGE);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, PARCHMENT);
    visuals.widgets.inactive.bg_fill = PANEL;
    visuals.widgets.inactive.weak_bg_fill = PANEL;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, EDGE);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, PARCHMENT);
    visuals.widgets.hovered.bg_fill = HOVER;
    visuals.widgets.hovered.weak_bg_fill = HOVER;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, GOLD_LIGHT);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, PARCHMENT);
    visuals.widgets.active.bg_fill = SELECTED;
    visuals.widgets.active.weak_bg_fill = SELECTED;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, GOLD_LIGHT);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, PARCHMENT);
    visuals.widgets.open.bg_fill = HOVER;
    visuals.widgets.open.weak_bg_fill = HOVER;
    visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0, GOLD_LIGHT);
    visuals.widgets.open.fg_stroke = egui::Stroke::new(1.0, PARCHMENT);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(14.0, 9.0);
    style
        .text_styles
        .insert(egui::TextStyle::Heading, egui::FontId::proportional(26.0));
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(15.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(16.0));
    style
        .text_styles
        .insert(egui::TextStyle::Small, egui::FontId::proportional(12.0));
    style
        .text_styles
        .insert(egui::TextStyle::Monospace, egui::FontId::proportional(13.0));
    ctx.set_style(style);
}

/// Gold is reserved for the main action. Keyboard focus keeps a visible outline.
fn play_button(ui: &mut egui::Ui, label: String) -> egui::Response {
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        for (visual, fill) in [
            (&mut widgets.inactive, GOLD),
            (&mut widgets.hovered, GOLD_LIGHT),
            (&mut widgets.active, GOLD_LIGHT),
            (&mut widgets.open, GOLD_LIGHT),
        ] {
            visual.bg_fill = fill;
            visual.weak_bg_fill = fill;
            visual.fg_stroke = egui::Stroke::new(1.0, DARK);
        }
        // On this light button, use a dark focus border rather than gold on gold.
        widgets.active.bg_stroke = egui::Stroke::new(2.0, DARK);
        ui.add_sized([168.0, 42.0], egui::Button::new(egui::RichText::new(label).strong()))
    }).inner
}

/// The crest of the project, drawn by the window itself.
fn crest(ui: &mut egui::Ui) {
    let (rect, _response) =
        ui.allocate_exact_size(egui::vec2(42.0, 50.0), egui::Sense::hover());
    let painter = ui.painter();
    let center = rect.center();
    let (w, h) = (rect.width(), rect.height());
    let shield = vec![
        egui::pos2(center.x - w / 2.0, center.y - h / 2.0),
        egui::pos2(center.x + w / 2.0, center.y - h / 2.0),
        egui::pos2(center.x + w / 2.0, center.y + h * 0.12),
        egui::pos2(center.x, center.y + h / 2.0),
        egui::pos2(center.x - w / 2.0, center.y + h * 0.12),
    ];
    painter.add(egui::Shape::convex_polygon(
        shield,
        PANEL,
        egui::Stroke::new(2.0, GOLD),
    ));
    // the little branch in the middle
    let gold = egui::Stroke::new(2.0, GOLD);
    painter.line_segment(
        [
            egui::pos2(center.x, center.y - h * 0.28),
            egui::pos2(center.x, center.y + h * 0.28),
        ],
        gold,
    );
    for step in [-0.16f32, 0.0, 0.16] {
        let y = center.y + h * step;
        painter.line_segment(
            [
                egui::pos2(center.x, y),
                egui::pos2(center.x - w * 0.22, y - h * 0.14),
            ],
            gold,
        );
        painter.line_segment(
            [
                egui::pos2(center.x, y),
                egui::pos2(center.x + w * 0.22, y - h * 0.14),
            ],
            gold,
        );
    }
}

impl Launcher {
    fn new(settings: config::Settings, data_dir: PathBuf) -> Launcher {
        let (sender, receiver) = channel();
        // The folder of the copy, if the launcher knows it.
        let folder = if settings.game_folder.trim().is_empty() {
            copy::locate(None)
                .map(|game| game.root.display().to_string())
                .unwrap_or_default()
        } else {
            settings.game_folder.clone()
        };
        Launcher {
            folder,
            language: settings.ui_language.clone(),
            log: String::new(),
            status: i18n::t(&settings.ui_language, "gui_ready").to_string(),
            busy: false,
            need_toolchain: false,
            building_since: None,
            setup_phase: None,
            picker: None,
            receiver: Some(receiver),
            sender,
            data_dir,
            settings,
            game: None,
            game_options: false,
            fullscreen: false,
            controls_open: false,
            controls_rect: egui::Rect::ZERO,
            gamepad: crate::gamepad::Gamepad::new(),
            rebinding_target: None,
            logo: None,
        }
    }

    fn log(&mut self, line: impl Into<String>) {
        let line = line.into();
        self.log.push_str(&line);
        self.log.push('\n');
        // The log also goes on the disk: the player can send the file
        // when the game does not start.
        use std::io::Write;
        let file = self.log_file();
        if let Some(folder) = file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(&file) {
            let _ = writeln!(file, "{line}");
        }
    }

    /// The file of the log of the launcher.
    fn log_file(&self) -> PathBuf {
        self.data_dir.join("logs").join("trivarda.log")
    }

    /// Keeps the settings on the disk.
    fn save(&mut self) {
        self.settings.ui_language = self.language.clone();
        self.settings.game_folder = self.folder.clone();
        let path = self.data_dir.join("settings.toml");
        if let Err(error) = self.settings.save(&path) {
            self.log(error);
        }
    }

    /// Reads what the background work says.
    fn drain(&mut self) {
        let Some(receiver) = self.receiver.take() else {
            return;
        };
        while let Ok(message) = receiver.try_recv() {
            match message {
                Message::Log(line) => self.log(line),
                Message::Phase(phase) => {
                    self.setup_phase = Some(phase);
                    let label = i18n::t(&self.language, phase.label()).to_string();
                    self.status = label.clone();
                    self.log(label);
                }
                Message::Done(status) => {
                    self.setup_phase = None;
                    self.busy = false;
                    self.building_since = None;
                    self.status = status;
                }
            }
        }
        self.receiver = Some(receiver);
    }

    /// The folder of the game. When it is empty the launcher looks for the
    /// copy in the usual places.
    fn folder(&self) -> Option<&Path> {
        if self.folder.trim().is_empty() {
            None
        } else {
            Some(Path::new(&self.folder))
        }
    }

    /// Looks for the copy of the game and says what it is.
    fn check(&mut self) {
        let language = self.language.clone();
        match copy::locate(self.folder()) {
            Ok(game) => {
                if self.folder.trim().is_empty() {
                    self.folder = game.root.display().to_string();
                    self.save();
                }
                let mut lines = Vec::new();
                lines.push(
                    i18n::t(&language, "copy_at").replace("{}", &game.root.display().to_string()),
                );
                lines.push(i18n::t(&language, "sha").replace("{}", &game.sha256));
                lines.push(
                    i18n::t(&language, "size").replace("{}", &format!("{} KiB", game.bytes / 1024)),
                );
                let known = copy::KNOWN_BUILDS
                    .iter()
                    .any(|(hash, _)| *hash == game.sha256);
                lines.push(
                    i18n::t(
                        &language,
                        if known { "known_build" } else { "unknown_build" },
                    )
                    .to_string(),
                );
                if !game.languages.is_empty() {
                    lines.push(
                        i18n::t(&language, "languages")
                            .replace("{}", &game.languages.join(", ")),
                    );
                }
                for line in lines {
                    self.log(line);
                }
                let ready = i18n::t(&language, "gui_ready").to_string();
                self.status = ready;
            }
            Err(_error) => {
                let message = i18n::t(&language, "gui_no_copy").to_string();
                self.status = message.clone();
                self.log(message);
                let looked = i18n::t(&language, "gui_looked").to_string();
                self.log(looked);
                for path in copy::known_locations() {
                    self.log(format!("  {}", path.display()));
                }
            }
        }
    }

    /// Translates the copy and builds it. This takes some minutes.
    fn translate(&mut self) {
        let language = self.language.clone();
        // The build needs Rust: when the machine has none, it is offered.
        let cargo = match toolchain::cargo() {
            Some(path) => path,
            None => {
                let message = i18n::t(&language, "gui_need_rust").to_string();
                self.status = message;
                self.need_toolchain = true;
                return;
            }
        };
        let game = match copy::locate(self.folder()) {
            Ok(game) => game,
            Err(_error) => {
                let message = i18n::t(&language, "gui_no_copy").to_string();
                self.status = message.clone();
                self.log(message);
                return;
            }
        };
        let data_dir = self.data_dir.clone();
        let sender = self.sender.clone();
        self.busy = true;
        self.building_since = Some(std::time::Instant::now());
        self.setup_phase = Some(setup::Phase::Read);
        self.status = i18n::t(&language, setup::Phase::Read.label()).to_string();
        thread::spawn(move || {
            let _ = sender.send(Message::Log(
                i18n::t(&language, "gui_translating").to_string(),
            ));
            let progress_sender = sender.clone();
            let mut progress = |step: setup::Step| {
                let message = match step {
                    setup::Step::Phase(phase) => Message::Phase(phase),
                    setup::Step::Line(line) => Message::Log(line),
                };
                let _ = progress_sender.send(message);
            };
            match setup::run(&game, &data_dir, crate::MAX_FUNCTIONS, &cargo, &mut progress) {
                Ok(outcome) => {
                    let mut lines = vec![i18n::t(&language, "translated")
                        .replacen("{}", &outcome.functions.to_string(), 1)
                        .replacen("{}", &outcome.instructions.to_string(), 1)
                        .replacen("{}", &outcome.unsupported.len().to_string(), 1)];
                    lines.push(
                        i18n::t(&language, "blocks").replace("{}", &outcome.blocks.to_string()),
                    );
                    if outcome.built {
                        lines.push(i18n::t(&language, "built").replace(
                            "{}",
                            &outcome.guest.display().to_string(),
                        ));
                    } else {
                        lines.push(i18n::t(&language, "build_failed").to_string());
                        if let Some(error) = &outcome.build_error {
                            lines.push(error.clone());
                        }
                    }
                    for line in lines {
                        let _ = sender.send(Message::Log(line));
                    }
                    let key = if outcome.built { "prepared" } else { "gui_failed" };
                    let _ = sender.send(Message::Done(i18n::t(&language, key).to_string()));
                }
                Err(error) => {
                    let _ = sender.send(Message::Log(error));
                    let done = i18n::t(&language, "gui_failed").to_string();
                    let _ = sender.send(Message::Done(done));
                }
            }
        });
    }

    /// Starts the translated game and shows what it says.
    fn play(&mut self, ctx: &egui::Context) {
        let language = self.language.clone();
        let game = match copy::locate(self.folder()) {
            Ok(game) => game,
            Err(_error) => {
                let message = i18n::t(&language, "gui_no_copy").to_string();
                self.status = message.clone();
                self.log(message);
                return;
            }
        };
        let guest = setup::guest(&self.data_dir);
        if setup::needs_build(&self.data_dir, &guest) {
            let message = i18n::t(&language, "gui_need_build").to_string();
            self.status = message;
            return;
        }
        static SHM_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let shm_name = format!(
            "trivarda-frame-{}-{}",
            std::process::id(),
            SHM_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        );
        let frame_shm = s3_runtime::frame_shm::FrameShm::create(&shm_name);
        let mut command = Command::new(&guest);
        command
            .arg(&game.exe)
            .current_dir(&game.root)
            .env("RECOMP_DATA_DIR", &self.data_dir)
            .env("TRIVARDA_GAME_LANGUAGE", &self.settings.game_language)
            .env("TRIVARDA_GAME_RESOLUTION", &self.settings.game_resolution)
            .env("RECOMP_AUDIO_VOLUME", self.settings.effective_audio_volume().to_string())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if frame_shm.is_some() {
            command.env(s3_runtime::frame_shm::ENV_VAR, &shm_name);
        }
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                self.status = error.to_string();
                return;
            }
        };
        let sender = self.sender.clone();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let sender_out = sender.clone();
        let sender_err = sender.clone();
        thread::spawn(move || {
            if let Some(stdout) = stdout {
                for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                    let _ = sender_out.send(Message::Log(line));
                }
            }
        });
        thread::spawn(move || {
            if let Some(stderr) = stderr {
                for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                    let _ = sender_err.send(Message::Log(line));
                }
            }
        });
        // The old picture goes away: the new game draws a new one.
        let _ = std::fs::remove_file(frame_path(&self.data_dir));
        self.game = Some(Game {
            child,
            texture: None,
            size: (0, 0),
            frame_seen: None,
            frame_shm,
            frame_seq: 0,
            frame_buf: Vec::new(),
            menu_slot: None,
            started: std::time::Instant::now(),
            no_frame_warned: false,
            applied_size: None,
            mouse: (-1, -1),
            mouse_down: [false; 3],
            keys_down: [false; 256],
        });
        self.busy = true;
        self.building_since = Some(std::time::Instant::now());
        let message = i18n::t(&language, "gui_starting").to_string();
        self.status = message.clone();
        self.log(message);
        let want_fullscreen = self.settings.screen_mode != "windowed";
        self.set_fullscreen(ctx, want_fullscreen);
    }

    /// Turns the borderless fullscreen of the game window on or off.
    fn set_fullscreen(&mut self, ctx: &egui::Context, on: bool) {
        if self.fullscreen == on {
            return;
        }
        self.fullscreen = on;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(!on));
        if !on {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(960.0, 680.0)));
        }
    }

    fn draw_settings(&mut self, ui: &mut egui::Ui) {
        let language = self.language.clone();
        let tr = |key| i18n::t(&language, key);
        egui::CollapsingHeader::new(tr("settings")).show(ui, |ui| self.settings_controls(ui));
    }

    fn settings_controls(&mut self, ui: &mut egui::Ui) {
        let language = self.language.clone();
        let tr = |key| i18n::t(&language, key);
        let mut changed = false;
        let mut mode_changed = false;
        let mut audio_changed = false;
        ui.strong(tr("options_graphics_language"));
        // Every choice has its name above it: the panel is narrow, and
        // the rows of a grid lie on each other when they are long.
        ui.label(tr("launcher_language"));
        ui.horizontal_wrapped(|ui| {
            changed |= ui.selectable_value(&mut self.language, "en".into(), "English").changed();
            changed |= ui.selectable_value(&mut self.language, "it".into(), "Italiano").changed();
        });
        ui.label(tr("game_language"));
        ui.horizontal_wrapped(|ui| {
            for (name, key) in GAME_LANGUAGES {
                changed |= ui
                    .selectable_value(&mut self.settings.game_language, name.to_string(), tr(key))
                    .changed();
            }
        });
        ui.label(tr("game_resolution"));
        ui.horizontal_wrapped(|ui| {
            for (value, key) in GAME_RESOLUTIONS {
                changed |= ui
                    .selectable_value(&mut self.settings.game_resolution, value.to_string(), tr(key))
                    .changed();
            }
        });
        ui.small(tr("game_resolution_note"));
        ui.label(tr("screen_mode"));
        ui.horizontal(|ui| {
            let fs = ui
                .selectable_value(&mut self.settings.screen_mode, "fullscreen".into(), tr("mode_fullscreen"))
                .changed();
            let win = ui
                .selectable_value(&mut self.settings.screen_mode, "windowed".into(), tr("mode_windowed"))
                .changed();
            if fs || win {
                changed = true;
                mode_changed = true;
            }
        });
        ui.label(tr("graphics_scale"));
        ui.horizontal_wrapped(|ui| {
            changed |= ui
                .selectable_value(&mut self.settings.screen_scale, "original".into(), tr("scale_original"))
                .changed();
            changed |= ui
                .selectable_value(&mut self.settings.screen_scale, "fit".into(), tr("scale_fit"))
                .changed();
            // The wide screen: the picture fills the whole screen, with no
            // black band on the sides.
            changed |= ui
                .selectable_value(&mut self.settings.screen_scale, "stretch".into(), tr("scale_stretch"))
                .changed();
        });
        ui.small(tr("widescreen_note"));
        ui.label(tr("graphics_filter"));
        ui.horizontal_wrapped(|ui| {
            changed |= ui
                .selectable_value(&mut self.settings.screen_filter, "sharp".into(), tr("filter_sharp"))
                .changed();
            changed |= ui
                .selectable_value(&mut self.settings.screen_filter, "smooth".into(), tr("filter_smooth"))
                .changed();
        });
        ui.small(tr("game_language_note"));
        ui.separator();
        ui.strong(tr("options_audio"));
        ui.label(tr("audio_volume"));
        let mut vol = self.settings.audio_volume as i32;
        if ui.add(egui::Slider::new(&mut vol, 0..=100).suffix("%")).changed() {
            self.settings.audio_volume = vol.clamp(0, 100) as u8;
            changed = true;
            audio_changed = true;
        }
        ui.label(tr("audio_mute"));
        if ui.checkbox(&mut self.settings.audio_muted, "").changed() {
            changed = true;
            audio_changed = true;
        }
        ui.separator();
        ui.strong(tr("options_controls"));
        if ui.checkbox(&mut self.settings.gamepad_enabled, tr("gamepad_enable")).changed() {
            changed = true;
        }
        ui.small(tr("gamepad_note"));
        for (label_key, target_name) in BINDABLE_TARGETS {
            let assigned = self
                .settings
                .controls
                .iter()
                .find(|(_, guest)| guest.as_str() == *target_name)
                .map(|(host, _)| host.as_str())
                .unwrap_or(*target_name);
            let button_text = if self.rebinding_target == Some(*target_name) {
                "...".to_string()
            } else {
                assigned.to_string()
            };
            ui.horizontal(|ui| {
                ui.label(tr(label_key));
                if ui.button(button_text).clicked() {
                    self.rebinding_target = Some(*target_name);
                }
            });
        }
        if self.rebinding_target.is_some() {
            ui.small(tr("controls_remap_hint"));
            let pressed_key = ui.ctx().input(|input| {
                input.events.iter().find_map(|ev| match ev {
                    egui::Event::Key { key, pressed: true, .. } => Some(*key),
                    _ => None,
                })
            });
            if let Some(key) = pressed_key {
                if key == egui::Key::Escape {
                    self.rebinding_target = None;
                } else if let (Some(target), Some(host)) = (self.rebinding_target.take(), key_name(key)) {
                    self.settings.controls.retain(|k, v| k != host && v != target);
                    if host != target {
                        self.settings.controls.insert(host.to_string(), target.to_string());
                    }
                    changed = true;
                }
            }
        }
        ui.horizontal(|ui| {
            if ui.button(tr("controls_wasd")).clicked() {
                self.settings.controls.retain(|k, v| {
                    !matches!(v.as_str(), "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight")
                        && !matches!(k.as_str(), "W" | "A" | "S" | "D")
                });
                self.settings.controls.insert("W".into(), "ArrowUp".into());
                self.settings.controls.insert("S".into(), "ArrowDown".into());
                self.settings.controls.insert("A".into(), "ArrowLeft".into());
                self.settings.controls.insert("D".into(), "ArrowRight".into());
                changed = true;
            }
            if ui.button(tr("controls_reset")).clicked() {
                self.settings.controls.clear();
                self.rebinding_target = None;
                changed = true;
            }
        });
        if mode_changed && self.game.is_some() {
            let want_fullscreen = self.settings.screen_mode != "windowed";
            self.set_fullscreen(ui.ctx(), want_fullscreen);
        }
        if audio_changed && self.game.is_some() {
            let vol = self.settings.effective_audio_volume();
            self.write_input(&format!("v {vol}\n"));
        }
        if changed {
            self.save();
        }
    }

    /// The scaling of the picture of the game: with the wide screen
    /// on, the picture fills the whole area; the other choices are the
    /// ones of the player.
    fn picture_scale(&self) -> &str {
        if self.settings.widescreen {
            "stretch"
        } else {
            self.settings.screen_scale.as_str()
        }
    }

    /// The window of the game: the picture it draws and what the player
    /// does with the mouse and with the keys.
    fn draw_game(&mut self, ctx: &egui::Context) {
        if ctx.input(|input| input.key_pressed(egui::Key::F11)) {
            self.set_fullscreen(ctx, !self.fullscreen);
        }
        // The window of the game wears the colours and the face of the
        // menu of the game: the panel of the options speaks like the game.
        ctx.set_visuals(game_menu::visuals());
        let mut style = (*ctx.style()).clone();
        game_menu::style(&mut style);
        ctx.set_style(style);
        let language = self.language.clone();
        let tr = move |key: &str| i18n::t(&language, key).to_string();
        let stop_label = tr("gui_stop");
        let back_label = tr("gui_back");
        let mut stop = false;
        let mut back = false;
        let mut options = false;
        let mut blocked = self.game_options;

        // When the game stops, the launcher comes back.
        let finished = self
            .game
            .as_mut()
            .and_then(|game| game.child.try_wait().ok().flatten());
        if let Some(status) = finished {
            // The code of the game says what happened: the player can
            // report it with the log.
            let message = format!("the game stopped with {status}");
            self.log(message.clone());
            self.status = message;
            self.stop_game();
            self.set_fullscreen(ctx, false);
            ctx.request_repaint();
            return;
        }

        // The picture of the screen of the game, when it is new.
        let filter = if self.settings.screen_filter == "smooth" {
            egui::TextureOptions::LINEAR
        } else {
            egui::TextureOptions::NEAREST
        };
        let mut fresh_frame = None;
        if let Some(game) = self.game.as_mut() {
            if let Some(shm) = &game.frame_shm {
                if let Some((seq, width, height, mode)) =
                    shm.read_copy(game.frame_seq, &mut game.frame_buf)
                {
                    if let Some(image) = decode_frame_pixels(
                        width as usize,
                        height as usize,
                        mode as usize,
                        &game.frame_buf,
                    ) {
                        fresh_frame = Some((image, (width as usize, height as usize), Some(seq), None));
                    }
                }
            } else {
                let stamp = frame_stamp(&self.data_dir);
                if game.frame_seen != stamp {
                    if let Some((image, size)) = load_frame(&self.data_dir) {
                        fresh_frame = Some((image, size, None, stamp));
                    }
                }
            }
        }
        let fullscreen = self.fullscreen;
        if let Some((image, size, seq, stamp)) = fresh_frame {
            let slot = game_menu::free_slot(&image);
            if let Some(game) = self.game.as_mut() {
                game.menu_slot = slot;
                if let Some(texture) = &mut game.texture {
                    texture.set(image, filter);
                } else {
                    game.texture = Some(ctx.load_texture("frame", image, filter));
                }
                game.size = size;
                // The game can change the mode while it runs (the F1 key):
                // the window follows it, so the picture stays whole.
                if game.applied_size != Some(size) {
                    game.applied_size = Some(size);
                    if !fullscreen {
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                            size.0 as f32 + PICTURE_MARGIN,
                            size.1 as f32 + TOOLBAR_HEIGHT + PICTURE_MARGIN,
                        )));
                    }
                }
                if let Some(seq) = seq {
                    game.frame_seq = seq;
                } else {
                    game.frame_seen = stamp;
                }
            }
        }

        // A game that draws nothing did not start: say it once, so the
        // player can report it with the log.
        let silent = self.game.as_mut().is_some_and(|game| {
            game.texture.is_none()
                && !game.no_frame_warned
                && game.started.elapsed() > std::time::Duration::from_secs(20)
        });
        if silent {
            if let Some(game) = self.game.as_mut() {
                game.no_frame_warned = true;
            }
            let message = format!(
                "the game did not draw anything in 20 seconds; the log is at {}",
                self.log_file().display()
            );
            self.log(message.clone());
            self.status = message;
        }

        // The toolbar is part of the window when windowed; in fullscreen the
        // picture takes the whole screen and the controls float over it.
        if !self.fullscreen {
            egui::TopBottomPanel::top("game-toolbar")
                .frame(
                    egui::Frame::new()
                        .fill(game_menu::BACKGROUND)
                        .inner_margin(egui::Margin::symmetric(8, 4)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        if ui.button(stop_label.clone()).clicked() {
                            stop = true;
                        }
                        if ui.button(back_label.clone()).clicked() {
                            back = true;
                        }
                        if ui.button(tr("game_options")).clicked() {
                            options = true;
                        }
                        if let Some(logo) = &self.logo {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                show_logo(ui, logo, egui::vec2(74.0, 40.0));
                            });
                        }
                    });
                });
        }

        if options {
            self.game_options = true;
            blocked = true;
        }
        let option_label = game_menu::option_word(&self.settings.game_language).to_string();
        let menu_slot = self.game.as_ref().and_then(|game| game.menu_slot);
        let mut picture_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::ZERO);
        let mut scale = 1.0f32;
        let mut dimensions = (0usize, 0usize);
        let mut painted = false;
        let mut controls: Vec<egui::Rect> = Vec::new();

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(egui::Color32::BLACK)
                    .inner_margin(if self.fullscreen {
                        egui::Margin::same(0)
                    } else {
                        egui::Margin::symmetric(4, 4)
                    }),
            )
            .show(ctx, |ui| {
                let available = ui.available_rect_before_wrap();
                if let Some(logo) = &self.logo {
                    let brand_time = self
                        .building_since
                        .and_then(|started| START_BRAND_TIME.checked_sub(started.elapsed()));
                    let waiting = self.game.as_ref().is_some_and(|game| game.texture.is_none());
                    if waiting || brand_time.is_some() {
                        ui.vertical_centered(|ui| {
                            ui.add_space((available.height() * 0.1).max(0.0));
                            show_logo(
                                ui,
                                logo,
                                egui::vec2(
                                    available.width().min(460.0),
                                    (available.height() * 0.7).max(1.0),
                                ),
                            );
                            if waiting {
                                ui.label(egui::RichText::new(tr("gui_waiting")).color(PARCHMENT));
                            }
                        });
                        ctx.request_repaint_after(std::time::Duration::from_millis(50));
                        return;
                    }
                }
                let (width, height) = self
                    .game
                    .as_ref()
                    .map(|game| game.size)
                    .unwrap_or((640, 480));
                if width == 0 || height == 0 {
                    ui.label(egui::RichText::new(tr("gui_waiting")).color(PARCHMENT));
                    return;
                }
                let (rect, _game_scale) = game_rect(
                    available,
                    (width, height),
                    self.picture_scale(),
                    self.fullscreen,
                );
                picture_rect = rect;

                scale = _game_scale;
                dimensions = (width, height);
                if let Some(game) = self.game.as_ref() {
                    if let Some(texture) = &game.texture {
                        ui.painter().image(
                            texture.id(),
                            rect,
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            egui::Color32::WHITE,
                        );
                    }
                }
                if let Some(slot) = menu_slot {
                    let button = game_menu::place(slot, picture_rect, dimensions);
                    let size = 12.0 * picture_rect.height() / dimensions.1 as f32;
                    // The button of the launcher wears the same look of the
                    // menu of the game: the light colour and the hand of
                    // the pointer when it is on it.
                    let hovered = ctx
                        .input(|input| input.pointer.hover_pos())
                        .is_some_and(|pos| button.contains(pos));
                    game_menu::draw(ui.painter(), button, &option_label, size, hovered);
                    if hovered {
                        ctx.set_cursor_icon(egui::CursorIcon::Grab);
                    }
                    if ui
                        .interact(button, ui.id().with("game-menu-options"), egui::Sense::click())
                        .clicked()
                    {
                        self.game_options = true;
                        blocked = true;
                    }
                    controls.push(button);
                }
                painted = true;
            });

        // The buttons of the launcher are a small tab in the corner: the
        // picture of the game is not covered until the player opens them.
        let screen = ctx.screen_rect();
        let tab = corner_tab(screen);
        let pointer = ctx.input(|input| input.pointer.hover_pos());
        if self.fullscreen && painted {
            if pointer.is_some_and(|pos| tab.contains(pos)) {
                self.controls_open = true;
            } else if self.controls_open
                && !pointer.is_some_and(|pos| self.controls_rect.contains(pos))
            {
                self.controls_open = false;
            }
            if self.controls_open || self.game_options {
                egui::Area::new(egui::Id::new("trivarda-game-controls"))
                    .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-6.0, 6.0))
                    .order(egui::Order::Foreground)
                    .show(ctx, |ui| {
                        let frame = egui::Frame::new()
                            .fill(egui::Color32::from_black_alpha(184))
                            .corner_radius(4.0)
                            .inner_margin(egui::Margin::symmetric(6, 4))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let stop_button = ui.button(stop_label.clone());
                                    controls.push(stop_button.rect);
                                    if stop_button.clicked() {
                                        stop = true;
                                    }
                                    let back_button = ui.button(back_label.clone());
                                    controls.push(back_button.rect);
                                    if back_button.clicked() {
                                        back = true;
                                    }
                                    let options_button = ui.button(tr("game_options"));
                                    controls.push(options_button.rect);
                                    if options_button.clicked() {
                                        self.game_options = true;
                                        blocked = true;
                                    }
                                });
                            });
                        self.controls_rect = frame.response.rect;
                    });
            } else {
                // The tab of the corner, in the colours of the game.
                let painter = ctx.layer_painter(egui::LayerId::new(
                    egui::Order::Foreground,
                    egui::Id::new("trivarda-game-tab"),
                ));
                painter.rect_filled(tab, 0.0, game_menu::FILL);
                painter.rect_stroke(
                    tab,
                    0.0,
                    egui::Stroke::new(1.0, game_menu::DARK),
                    egui::StrokeKind::Inside,
                );
                for line in 0..3 {
                    let y = tab.top() + 6.0 + line as f32 * 5.0;
                    painter.rect_filled(
                        egui::Rect::from_min_size(
                            egui::pos2(tab.left() + 6.0, y),
                            egui::vec2(12.0, 2.0),
                        ),
                        0.0,
                        game_menu::DARK,
                    );
                }
                controls.push(tab);
            }
        }

        if painted {
            if let Some(pointer) = ctx
                .input(|input| input.pointer.hover_pos())
                .filter(|pos| {
                    !blocked
                        && picture_rect.contains(*pos)
                        && !controls.iter().any(|control| control.contains(*pos))
                })
            {
                let _ = scale;
                let x = ((pointer.x - picture_rect.min.x) * dimensions.0 as f32 / picture_rect.width()).floor() as i32;
                let y = ((pointer.y - picture_rect.min.y) * dimensions.1 as f32 / picture_rect.height()).floor() as i32;
                let x = x.clamp(0, dimensions.0 as i32 - 1);
                let y = y.clamp(0, dimensions.1 as i32 - 1);
                let changed = self.game.as_ref().map(|game| game.mouse != (x, y)).unwrap_or(true);
                if changed {
                    if let Some(game) = self.game.as_mut() {
                        game.mouse = (x, y);
                    }
                    self.write_input(&format!("m {x} {y}\n"));
                }
            }
            // The buttons of the mouse.
            for event in ctx.input(|input| input.events.clone()) {
                if let egui::Event::PointerButton { pos, button, pressed, .. } = event {
                    let number = match button {
                        egui::PointerButton::Primary => 1,
                        egui::PointerButton::Secondary => 2,
                        egui::PointerButton::Middle => 3,
                        _ => continue,
                    };
                    let Some(game) = self.game.as_mut() else { continue };
                    let slot = &mut game.mouse_down[number - 1];
                    if !send_game_button_in(picture_rect, &controls, blocked, pos, pressed, *slot) {
                        continue;
                    }
                    *slot = pressed;
                    self.write_input(&mouse_command(
                        pressed,
                        number,
                        pos,
                        picture_rect,
                        dimensions,
                    ));
                } else if let egui::Event::MouseWheel { delta, .. } = event {
                    if !blocked && delta.y != 0.0 {
                        let notches = (delta.y / 50.0).round() as i32;
                        let step = if notches == 0 {
                            if delta.y > 0.0 { 120 } else { -120 }
                        } else {
                            notches * 120
                        };
                        self.write_input(&format!("w {step}\n"));
                    }
                }
            }
        }

        if self.game_options {
            self.draw_options(ctx);
        }

        // Releases must still reach the guest for keys it saw pressed
        // before the options panel opened.
        if self.rebinding_target.is_none() {
            for event in ctx.input(|input| input.events.clone()) {
                if let egui::Event::Key { key, pressed, .. } = event {
                    if key == egui::Key::F11 {
                        continue;
                    }
                    let Some(code) = remap_key(key, &self.settings.controls) else { continue };
                    let Some(game) = self.game.as_mut() else { continue };
                    let slot = &mut game.keys_down[code as usize];
                    if (pressed && blocked) || (!pressed && !*slot) {
                        continue;
                    }
                    *slot = pressed;
                    self.write_input(&format!("k {code} {}\n", u8::from(pressed)));
                }
            }
        }

        if self.settings.gamepad_enabled && !blocked && painted {
            if let Some(curr) = self.gamepad.poll() {
                let prev = self.gamepad.prev;
                self.gamepad.prev = curr;
                let actions = crate::gamepad::translate_pad(prev, curr, &mut self.gamepad.cursor, dimensions);
                for action in actions {
                    match action {
                        crate::gamepad::PadAction::Move(x, y) => {
                            if let Some(game) = self.game.as_mut() {
                                game.mouse = (x, y);
                            }
                            self.write_input(&format!("m {x} {y}\n"));
                        }
                        crate::gamepad::PadAction::MouseButton(button, down) => {
                            let (x, y) = (self.gamepad.cursor.0.round() as i32, self.gamepad.cursor.1.round() as i32);
                            let tag = if down { "d" } else { "u" };
                            self.write_input(&format!("{tag} {button} {x} {y}\n"));
                        }
                        crate::gamepad::PadAction::Wheel(delta) => {
                            self.write_input(&format!("w {delta}\n"));
                        }
                        crate::gamepad::PadAction::Key(code, down) => {
                            self.write_input(&format!("k {code} {}\n", u8::from(down)));
                        }
                    }
                }
            }
        }

        if stop || back {
            self.stop_game();
            if self.fullscreen {
                self.set_fullscreen(ctx, false);
            }
        }
        if self.game.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(8));
        }
    }

    /// The panel of the options, over the picture of the game.
    ///
    /// The panel is drawn here and not as a window of egui: it must be
    /// in the middle of the screen and never bigger than it, or the
    /// player loses the lines at the top and at the bottom.
    fn draw_options(&mut self, ctx: &egui::Context) {
        let screen = ctx.screen_rect();
        let width = 430.0f32.min(screen.width() - 24.0).max(240.0);
        // The panel leaves room for the buttons of the launcher, that sit
        // in the corner on the right.
        let height = (screen.height() - 140.0).min(760.0).max(240.0);
        let panel = egui::Rect::from_center_size(screen.center(), egui::vec2(width, height));
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Middle,
            egui::Id::new("trivarda-options-frame"),
        ));
        // The panel and its title, in the colours of the menu of the game.
        painter.rect_filled(panel, 0.0, game_menu::BACKGROUND);
        let title = egui::Rect::from_min_size(panel.min, egui::vec2(width, 34.0));
        painter.rect_filled(title, 0.0, game_menu::GOLD);
        painter.rect_stroke(
            panel,
            0.0,
            egui::Stroke::new(1.0, game_menu::DARK),
            egui::StrokeKind::Inside,
        );
        let language = self.language.clone();
        let label = i18n::t(&language, "game_options").to_string();
        painter.text(
            title.center(),
            egui::Align2::CENTER_CENTER,
            label,
            game_menu::font_id(16.0),
            game_menu::TEXT,
        );
        // The button that closes the panel.
        let close = egui::Rect::from_min_size(
            egui::pos2(panel.right() - 32.0, panel.top() + 4.0),
            egui::vec2(28.0, 26.0),
        );
        painter.text(
            close.center(),
            egui::Align2::CENTER_CENTER,
            "X",
            game_menu::font_id(14.0),
            game_menu::TEXT,
        );
        // The choices of the player, in a scroll area.
        let area = egui::Rect::from_min_size(
            egui::pos2(panel.left() + 8.0, panel.top() + 40.0),
            egui::vec2(width - 16.0, height - 48.0),
        );
        egui::Area::new(egui::Id::new("trivarda-game-options"))
            .fixed_pos(area.min)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.set_width(area.width());
                ui.set_max_height(area.height());
                egui::ScrollArea::vertical()
                    .max_height(area.height())
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.settings_controls(ui));
            });
        // A click on the X closes the panel.
        if ctx.input(|input| input.pointer.any_released()) {
            if let Some(pos) = ctx.input(|input| input.pointer.hover_pos()) {
                if close.contains(pos) {
                    self.game_options = false;
                }
            }
        }
    }
    /// Writes what the player does in the file the guest reads.
    fn write_input(&self, line: &str) {
        use std::io::Write;
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(input_path(&self.data_dir))
        {
            let _ = file.write_all(line.as_bytes());
        }
    }

    /// Stops the game, if it runs.
    fn stop_game(&mut self) {
        if let Some(mut game) = self.game.take() {
            let _ = game.child.kill();
            let _ = game.child.wait();
        }
        self.busy = false;
        self.building_since = None;
        self.game_options = false;
        // The buttons of the launcher start closed again with the next
        // game: they open when the player puts the pointer on the tab.
        self.controls_open = false;
    }

    /// The window of the launcher.
    fn draw(&mut self, ctx: &egui::Context) {
        let language = self.language.clone();
        let tr = move |key: &str| i18n::t(&language, key).to_string();
        let folder_label = tr("gui_folder");
        let browse_label = tr("gui_browse");
        let check_label = tr("gui_check");
        let translate_label = tr("gui_translate");
        let play_label = tr("gui_play");
        let language_label = tr("gui_language");
        let tagline = tr("gui_tagline");
        let log_label = tr("gui_details");
        let data_label = format!("{}: {}", tr("gui_data_dir"), self.data_dir.display());
        let log_file_label = format!("{}: {}", tr("gui_log_file"), self.log_file().display());
        // Where the game program is, so that it can be run by hand too.
        let exe_label = tr("gui_exe").replace("{}", &setup::guest(&self.data_dir).display().to_string());

        egui::TopBottomPanel::top("top")
            .frame(
                egui::Frame::new()
                    .fill(PANEL)
                    .inner_margin(egui::Margin::symmetric(16, 12)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(logo) = &self.logo {
                        show_logo(ui, logo, egui::vec2(112.0, 76.0));
                    } else {
                        crest(ui);
                    }
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(tr("gui_title"))
                                .color(GOLD_LIGHT)
                                .size(28.0)
                                .strong(),
                        );
                        ui.label(egui::RichText::new(tagline).color(MUTED).size(13.0));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::ComboBox::from_label(language_label)
                            .selected_text(if self.language.starts_with("it") {
                                "Italiano"
                            } else {
                                "English"
                            })
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(!self.language.starts_with("it"), "English")
                                    .clicked()
                                {
                                    self.language = "en".to_string();
                                    self.save();
                                }
                                if ui
                                    .selectable_label(self.language.starts_with("it"), "Italiano")
                                    .clicked()
                                {
                                    self.language = "it".to_string();
                                    self.save();
                                }
                            });
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(EARTH).inner_margin(egui::Margin::symmetric(16, 14)))
            .show(ctx, |ui| {
                self.draw_settings(ui);
                egui::Frame::new()
                    .fill(PANEL)
                    .stroke(egui::Stroke::new(1.0, EDGE))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(14, 12))
                    .show(ui, |ui| {
                        ui.strong(folder_label);
                        ui.horizontal_wrapped(|ui| {
                            let available = ui.available_width();
                            ui.add(
                                egui::TextEdit::singleline(&mut self.folder)
                                    .desired_width((available - 136.0).clamp(120.0, 530.0))
                                    .hint_text("C:\\...\\Settlers 3 Ultimate"),
                            );
                            if ui.button(browse_label).clicked() {
                                self.picker = Some(Picker::new(Path::new(&self.folder)));
                            }
                        });
                    });
                ui.add_space(12.0);
                ui.add_enabled_ui(!self.busy, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if play_button(ui, play_label).clicked() {
                            self.play(ui.ctx());
                        }
                        if ui.button(check_label).clicked() {
                            self.check();
                        }
                        if ui.button(translate_label).clicked() {
                            self.translate();
                        }
                    });
                });
                ui.add_space(12.0);
                // When the machine has no Rust, it is offered here.
                if self.need_toolchain {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(tr("gui_need_rust")).color(PARCHMENT));
                        if ui.button(tr("gui_install_rust")).clicked() {
                            self.need_toolchain = false;
                            self.busy = true;
                            self.building_since = Some(std::time::Instant::now());
                            let sender = self.sender.clone();
                            let language = self.language.clone();
                            thread::spawn(move || {
                                let mut say = |text: &str| {
                                    let _ = sender.send(Message::Log(text.to_string()));
                                };
                                match toolchain::install(&mut say) {
                                    Ok(path) => {
                                        let _ = sender.send(Message::Log(
                                            path.display().to_string(),
                                        ));
                                        let done =
                                            i18n::t(&language, "gui_toolchain_ready").to_string();
                                        let _ = sender.send(Message::Done(done));
                                    }
                                    Err(error) => {
                                        let _ = sender.send(Message::Log(error.clone()));
                                        let _ = sender.send(Message::Done(error));
                                    }
                                }
                            });
                        }
                    });
                    ui.add_space(10.0);
                }
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("•").color(if self.busy { GOLD } else { MUTED }).size(18.0));
                    // While the work runs, the time it takes is shown too.
                    let status = match self.building_since {
                        Some(start) => {
                            let seconds = start.elapsed().as_secs();
                            format!("{} ({}:{:02})", self.status, seconds / 60, seconds % 60)
                        }
                        None => self.status.clone(),
                    };
                    ui.label(egui::RichText::new(status).color(PARCHMENT));
                });
                if let Some(phase) = self.setup_phase {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.strong(phase.caption(&self.language));
                    });
                    ui.add(
                        egui::ProgressBar::new(f32::from(phase.completed()) / 4.0)
                            .desired_width(ui.available_width())
                            .desired_height(8.0)
                            .fill(GOLD),
                    );
                    ui.label(
                        egui::RichText::new(i18n::t(&self.language, "setup_note"))
                            .color(MUTED)
                            .size(12.0),
                    );
                }
                ui.add_space(8.0);
                egui::CollapsingHeader::new(log_label).show(ui, |ui| {
                    egui::Frame::new()
                        .fill(DARKEST)
                        .stroke(egui::Stroke::new(1.0, EDGE))
                        .corner_radius(6.0)
                        .inner_margin(egui::Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .stick_to_bottom(true)
                                .auto_shrink([false, false])
                                .max_height(220.0)
                                .show(ui, |ui| {
                                    ui.label(egui::RichText::new(&self.log).monospace().color(PARCHMENT));
                                });
                        });
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(log_file_label).color(MUTED).size(12.0));
                    ui.label(egui::RichText::new(data_label).color(MUTED).size(12.0));
                    ui.label(egui::RichText::new(exe_label).color(MUTED).size(12.0));
                });
            });

        self.draw_picker(ctx, &tr);
    }

    /// The browser of the folders.
    fn draw_picker(&mut self, ctx: &egui::Context, tr: &dyn Fn(&str) -> String) {
        let mut choice: Option<Option<PathBuf>> = None;
        if let Some(picker) = &mut self.picker {
            egui::Window::new(tr("gui_picker_title"))
                .collapsible(false)
                .resizable(false)
                .default_width(460.0)
                .show(ctx, |ui| {
                    ui.label(egui::RichText::new(picker.dir.display().to_string()).color(GOLD));
                    if !picker.error.is_empty() {
                        ui.colored_label(egui::Color32::LIGHT_RED, &picker.error);
                    }
                    ui.separator();
                    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                        if let Some(parent) = picker.dir.parent().map(Path::to_path_buf) {
                            if ui.button("..").clicked() {
                                picker.dir = parent;
                                picker.refresh();
                            }
                        }
                        for index in 0..picker.entries.len() {
                            let entry = picker.entries[index].clone();
                            let name = entry
                                .file_name()
                                .map(|name| name.to_string_lossy().to_string())
                                .unwrap_or_default();
                            if ui.button(name).clicked() {
                                picker.dir = entry;
                                picker.refresh();
                            }
                        }
                    });
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button(tr("gui_use")).clicked() {
                            choice = Some(Some(picker.dir.clone()));
                        }
                        if ui.button(tr("gui_cancel")).clicked() {
                            choice = Some(None);
                        }
                    });
                });
        }
        match choice {
            Some(Some(dir)) => {
                self.folder = dir.display().to_string();
                self.picker = None;
                self.save();
            }
            Some(None) => self.picker = None,
            None => {}
        }
    }
}

impl eframe::App for Launcher {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        theme(ctx);
        self.drain();
        if self.game.is_some() {
            self.draw_game(ctx);
            return;
        }
        self.draw(ctx);
    }
}

/// The file of the font of the game, if the system has it.
///
/// The game asks GDI for MS Sans Serif; on Windows the closest face is
/// Microsoft Sans Serif, in the folder of the fonts of the system.
fn game_font_bytes() -> Option<Vec<u8>> {
    let folder = std::env::var_os("WINDIR")?;
    for name in ["micross.ttf", "arial.ttf"] {
        let path = PathBuf::from(&folder).join("Fonts").join(name);
        if let Ok(bytes) = std::fs::read(path) {
            return Some(bytes);
        }
    }
    None
}

/// Puts the font of the game in the window of the launcher.
///
/// The words of the button of the menu are then the ones of the game.
fn install_game_font(ctx: &egui::Context) {
    let Some(bytes) = game_font_bytes() else {
        return;
    };
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        game_menu::FONT_FAMILY.to_string(),
        std::sync::Arc::new(egui::FontData::from_owned(bytes)),
    );
    fonts.families.insert(
        egui::FontFamily::Name(std::sync::Arc::from(game_menu::FONT_FAMILY)),
        vec![game_menu::FONT_FAMILY.to_string()],
    );
    ctx.set_fonts(fonts);
    game_menu::set_font_installed(true);
}

/// Opens the window of the launcher.
pub fn run(settings: config::Settings, data_dir: PathBuf, play: bool) {
    let mut viewport = egui::ViewportBuilder::default().with_inner_size([960.0, 680.0]);
    if play && settings.screen_mode != "windowed" {
        viewport = viewport.with_fullscreen(true).with_decorations(false);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let title = i18n::t(&settings.ui_language, "gui_title").to_string();
    eframe::run_native(&title, options, Box::new(move |cc| {
        let mut launcher = Launcher::new(settings, data_dir);
        launcher.logo = logo_texture(&cc.egui_ctx);
        install_game_font(&cc.egui_ctx);
        launcher.fullscreen = play;
        if play {
            launcher.play(&cc.egui_ctx);
        }
        Ok(Box::new(launcher))
    }))
    .expect("the window of the launcher did not open");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_launcher_reads_sixteen_bit_frames_and_keeps_the_pixels() {
        let dir = std::env::temp_dir().join(format!(
            "trivarda-frame-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let mut file = Vec::new();
        file.extend_from_slice(&2u32.to_le_bytes());
        file.extend_from_slice(&1u32.to_le_bytes());
        file.extend_from_slice(&2u32.to_le_bytes());
        file.extend_from_slice(&0xF800u16.to_le_bytes());
        file.extend_from_slice(&0x07E0u16.to_le_bytes());
        std::fs::write(frame_path(&dir), &file).unwrap();
        let (image, size) = load_frame(&dir).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(size, (2, 1));
        assert_eq!(image.pixels[0], egui::Color32::from_rgb(255, 0, 0));
        assert_eq!(image.pixels[1], egui::Color32::from_rgb(0, 255, 0));
    }

    #[test]
    fn the_launcher_reads_shared_memory_frames_and_skips_unchanged_sequence() {
        let name = format!("trivarda-launcher-shm-{}", std::process::id());
        let reader = s3_runtime::frame_shm::FrameShm::create(&name).expect("create shm");
        let mut writer = s3_runtime::frame_shm::FrameShm::open(&name).expect("open shm");
        let mut raw = Vec::new();
        raw.extend_from_slice(&0xF800u16.to_le_bytes());
        raw.extend_from_slice(&0x07E0u16.to_le_bytes());
        assert!(writer.write_rgb565_rows(2, 1, 4, &raw));
        let mut buf = Vec::new();
        let (seq, width, height, mode) = reader.read_copy(0, &mut buf).expect("read shm");
        let image = decode_frame_pixels(width as usize, height as usize, mode as usize, &buf)
            .expect("decode rgb565");
        assert_eq!((width, height), (2, 1));
        assert_eq!(image.pixels[0], egui::Color32::from_rgb(255, 0, 0));
        assert_eq!(image.pixels[1], egui::Color32::from_rgb(0, 255, 0));
        assert!(reader.read_copy(seq, &mut buf).is_none());
    }

    #[test]
    fn setup_bar_updates_phase_without_a_percentage_and_stops_on_error() {
        let mut settings = config::Settings::default();
        settings.ui_language = "it".into();
        let mut ui = Launcher::new(settings, std::env::temp_dir());
        ui.busy = true;
        ui.building_since = Some(std::time::Instant::now());
        ui.sender.send(Message::Phase(setup::Phase::Build)).unwrap();
        ui.drain();
        let phase = ui.setup_phase.expect("compilation phase visible");
        assert_eq!(phase.completed(), 3);
        assert!(phase.caption("it").contains("Compilazione"));
        assert!(phase.caption("en").contains("Building"));
        assert!(!phase.caption("it").contains('%'));

        fn has_caption(shape: &egui::Shape, caption: &str) -> bool {
            match shape {
                egui::Shape::Text(text) => text.galley.text() == caption,
                egui::Shape::Vec(shapes) => shapes.iter().any(|s| has_caption(s, caption)),
                _ => false,
            }
        }
        let ctx = egui::Context::default();
        for (language, width) in [("it", 640.0), ("en", 1040.0)] {
            ui.language = language.into();
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO, egui::vec2(width, 640.0),
                    )),
                    ..Default::default()
                },
                |ctx| ui.draw(ctx),
            );
            assert!(output.shapes.iter().any(|s| has_caption(&s.shape, &phase.caption(language))));
            let note = i18n::t(language, "setup_note");
            assert!(output.shapes.iter().any(|s| has_caption(&s.shape, note)));
        }
        ui.sender.send(Message::Done("Compilazione non riuscita".into())).unwrap();
        ui.drain();
        assert!(ui.setup_phase.is_none());
        assert!(!ui.busy);
        assert_eq!(ui.status, "Compilazione non riuscita");
    }

    #[test]
    fn in_game_options_capture_clicks_without_stranding_guest_buttons() {
        let game = egui::Rect::from_min_size(egui::pos2(16.0, 48.0), egui::vec2(800.0, 600.0));
        let options = egui::Rect::from_min_size(egui::pos2(300.0, 300.0), egui::vec2(80.0, 24.0));
        let point = options.center();
        assert!(game.contains(point));
        assert!(!send_game_button(game, options, false, point, true, false));
        assert!(!send_game_button(game, options, true, game.center(), true, false));
        assert!(send_game_button(game, options, false, game.center(), true, false));
        assert!(send_game_button(game, options, true, point, false, true));
        assert!(!send_game_button(game, options, true, point, false, false));
    }

    /// A child that waits, so the game looks like it runs.
    fn sleeping_child() -> std::process::Child {
        #[cfg(windows)]
        {
            Command::new("ping")
                .args(["-n", "30", "127.0.0.1"])
                .stdout(Stdio::null())
                .spawn()
                .unwrap()
        }
        #[cfg(not(windows))]
        {
            Command::new("sleep").arg("30").spawn().unwrap()
        }
    }

    #[test]
    fn clicking_options_on_the_game_view_opens_the_panel() {
        let ctx = egui::Context::default();
        let data = std::env::temp_dir().join(format!(
            "trivarda-options-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        let mut settings = config::Settings::default();
        settings.game_folder = "unused".into();
        settings.ui_language = "it".into();
        let mut launcher = Launcher::new(settings, data.clone());
        let child = sleeping_child();
        launcher.game = Some(Game {
            child,
            texture: None,
            size: (800, 600),
            frame_seen: None,
            frame_shm: None,
            frame_seq: 0,
            frame_buf: Vec::new(),
            menu_slot: None,
            started: std::time::Instant::now(),
            no_frame_warned: false,
            applied_size: None,
            mouse: (-1, -1),
            mouse_down: [false; 3],
            keys_down: [false; 256],
        });
        let run = |launcher: &mut Launcher, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(960.0, 680.0))),
                    events,
                    ..Default::default()
                },
                |ctx| launcher.draw_game(ctx),
            )
        };
        fn position(shape: &egui::Shape, label: &str) -> Option<egui::Pos2> {
            match shape {
                egui::Shape::Text(text) if text.galley.text() == label => {
                    Some(text.pos + text.galley.rect.center().to_vec2())
                }
                egui::Shape::Vec(children) => children.iter().find_map(|x| position(x, label)),
                _ => None,
            }
        }
        let first = run(&mut launcher, Vec::new());
        let button = first.shapes.iter().find_map(|x| position(&x.shape, "Opzioni"));
        let shown = button.map(|button| {
            let press = |pressed| egui::Event::PointerButton {
                pos: button,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            run(&mut launcher, vec![egui::Event::PointerMoved(button)]);
            run(&mut launcher, vec![press(true)]);
            run(&mut launcher, vec![press(false)]);
            let panel = run(&mut launcher, Vec::new());
            launcher.game_options && panel.shapes.iter().any(|x| position(&x.shape, "Audio").is_some())
        });
        launcher.stop_game();
        assert_eq!(shown, Some(true));
    }

    #[test]
    fn the_options_button_of_the_menu_of_the_game_opens_the_panel() {
        let ctx = egui::Context::default();
        let data = std::env::temp_dir().join(format!(
            "trivarda-menu-test-{}",
            std::process::id()
        ));
        let mut settings = config::Settings::default();
        settings.game_folder = "unused".into();
        settings.ui_language = "en".into();
        // The game speaks German, so the button of the menu says
        // "Optionen" and the button of the toolbar says "Options".
        settings.game_language = "German".into();
        let mut launcher = Launcher::new(settings, data);
        let image = egui::ColorImage::new([800, 600], egui::Color32::from_rgb(160, 148, 80));
        let texture = ctx.load_texture("frame", image, egui::TextureOptions::NEAREST);
        launcher.game = Some(Game {
            child: sleeping_child(),
            texture: Some(texture),
            size: (800, 600),
            frame_seen: None,
            frame_shm: None,
            frame_seq: 0,
            frame_buf: Vec::new(),
            menu_slot: Some(egui::Rect::from_min_max(
                egui::pos2(80.0, 370.0),
                egui::pos2(252.0, 402.0),
            )),
            started: std::time::Instant::now(),
            no_frame_warned: false,
            applied_size: None,
            mouse: (-1, -1),
            mouse_down: [false; 3],
            keys_down: [false; 256],
        });
        let run = |launcher: &mut Launcher, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(960.0, 680.0))),
                    events,
                    ..Default::default()
                },
                |ctx| launcher.draw_game(ctx),
            )
        };
        fn position(shape: &egui::Shape, label: &str) -> Option<egui::Pos2> {
            match shape {
                egui::Shape::Text(text) if text.galley.text() == label => {
                    Some(text.pos + text.galley.rect.center().to_vec2())
                }
                egui::Shape::Vec(children) => children.iter().find_map(|x| position(x, label)),
                _ => None,
            }
        }
        let first = run(&mut launcher, Vec::new());
        let button = first.shapes.iter().find_map(|x| position(&x.shape, "Optionen"));
        assert!(button.is_some(), "the button of the menu is drawn");
        let button = button.unwrap();
        let press = |pressed| egui::Event::PointerButton {
            pos: button,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        run(&mut launcher, vec![egui::Event::PointerMoved(button)]);
        run(&mut launcher, vec![press(true)]);
        run(&mut launcher, vec![press(false)]);
        let panel = run(&mut launcher, Vec::new());
        assert!(launcher.game_options);
        assert!(panel.shapes.iter().any(|x| position(&x.shape, "Audio").is_some()));
        launcher.stop_game();
    }

    #[test]
    fn click_packet_includes_scaled_game_coordinates() {
        let rect = egui::Rect::from_min_size(egui::pos2(20.0, 60.0), egui::vec2(400.0, 300.0));
        assert_eq!(mouse_command(true, 1, egui::pos2(103.0, 77.0), rect, (800, 600)), "d 1 166 34\n");
        assert_eq!(mouse_command(false, 1, egui::pos2(421.0, 400.0), rect, (800, 600)), "u 1 799 599\n");
    }

    #[test]
    fn fullscreen_and_fit_scale_the_picture_without_distorting_it() {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1080.0));
        let (full, scale) = game_rect(screen, (640, 480), "original", true);
        assert!(scale > 1.0, "fullscreen scales up even when original is configured");
        assert!((full.width() / full.height() - 4.0 / 3.0).abs() < 0.001);
        assert!((full.height() - 1080.0).abs() < 0.01);
        assert!((full.center() - screen.center()).length() < 0.01);

        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(960.0, 680.0));
        let (original, original_scale) = game_rect(window, (640, 480), "original", false);
        assert!((original_scale - 1.0).abs() < 0.001, "original never scales up in a window");
        assert!((original.width() - 640.0).abs() < 0.01);
        let (fit, fit_scale) = game_rect(window, (640, 480), "fit", false);
        assert!(fit_scale > 1.0);
        assert!((fit.height() - 680.0).abs() < 0.01);
        assert!((fit.width() / fit.height() - 4.0 / 3.0).abs() < 0.001);
        assert!((fit.center() - window.center()).length() < 0.01);
    }

    #[test]
    fn f11_toggles_the_game_fullscreen_state() {
        let ctx = egui::Context::default();
        let mut settings = config::Settings::default();
        settings.game_folder = "unused".into();
        let mut launcher = Launcher::new(settings, std::env::temp_dir());
        #[cfg(windows)]
        let child = Command::new("ping")
            .args(["-n", "30", "127.0.0.1"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        #[cfg(not(windows))]
        let child = Command::new("sleep").arg("30").spawn().unwrap();
        launcher.game = Some(Game {
            child,
            texture: None,
            size: (640, 480),
            frame_seen: None,
            frame_shm: None,
            frame_seq: 0,
            frame_buf: Vec::new(),
            menu_slot: None,
            started: std::time::Instant::now(),
            no_frame_warned: false,
            applied_size: None,
            mouse: (-1, -1),
            mouse_down: [false; 3],
            keys_down: [false; 256],
        });
        let key = |pressed| egui::Event::Key {
            key: egui::Key::F11,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(960.0, 680.0))),
                events: vec![key(true), key(false)],
                ..Default::default()
            },
            |ctx| launcher.draw_game(ctx),
        );
        assert!(launcher.fullscreen);
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(960.0, 680.0))),
                events: vec![key(true), key(false)],
                ..Default::default()
            },
            |ctx| launcher.draw_game(ctx),
        );
        assert!(!launcher.fullscreen);
        launcher.stop_game();
    }

    #[test]
    fn stretch_fills_widescreen_and_remap_key_applies_custom_bindings() {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1080.0));
        let (stretched, _) = game_rect(screen, (640, 480), "stretch", true);
        assert!((stretched.width() - 1920.0).abs() < 0.01);
        assert!((stretched.height() - 1080.0).abs() < 0.01);

        let mut controls = std::collections::BTreeMap::new();
        assert_eq!(remap_key(egui::Key::W, &controls), Some(0x57));
        controls.insert("W".into(), "ArrowUp".into());
        assert_eq!(remap_key(egui::Key::W, &controls), Some(0x26));
        assert_eq!(remap_key(egui::Key::A, &controls), Some(0x41));
    }

    #[test]
    fn startup_logo_decodes() {
        let logo = eframe::icon_data::from_png_bytes(TRIVARDA_LOGO).unwrap();
        assert!(logo.width > 0 && logo.height > 0);
        assert_eq!(logo.rgba.len(), (logo.width * logo.height * 4) as usize);
    }

    #[test]
    fn the_words_of_the_options_do_not_lie_on_each_other() {
        let mut settings = config::Settings::default();
        settings.ui_language = "en".into();
        let mut launcher = Launcher::new(settings, std::env::temp_dir());
        launcher.language = "en".into();
        let ctx = egui::Context::default();
        fn texts(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::Shape::Text(text) => {
                    out.push((text.galley.text().to_string(), text.visual_bounding_rect()));
                }
                egui::Shape::Vec(children) => {
                    for child in children {
                        texts(child, out);
                    }
                }
                _ => {}
            }
        }
        for width in [280.0_f32, 360.0, 520.0] {
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 640.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| launcher.settings_controls(ui));
                },
            );
            let mut words = Vec::new();
            for shape in &output.shapes {
                texts(&shape.shape, &mut words);
            }
            let find = |caption: &str| {
                words
                    .iter()
                    .find(|(text, _)| text == caption)
                    .map(|(_, rect)| *rect)
            };
            let sharp = find("Sharp").expect("the word Sharp");
            let smooth = find("Smooth").expect("the word Smooth");
            assert!(
                !sharp.intersects(smooth),
                "the two words of the filter lie on each other at {width} pixels"
            );
        }
    }






    /// A launcher with a game that draws a picture, for the tests of the
    /// view of the game.
    fn launcher_with_game(ctx: &egui::Context) -> Launcher {
        let mut settings = config::Settings::default();
        settings.game_folder = "unused".into();
        settings.ui_language = "en".into();
        let mut launcher = Launcher::new(settings, std::env::temp_dir());
        launcher.language = "en".into();
        let texture = ctx.load_texture(
            "frame",
            egui::ColorImage::new([2, 2], egui::Color32::BLACK),
            egui::TextureOptions::default(),
        );
        #[cfg(windows)]
        let child = Command::new("ping")
            .args(["-n", "30", "127.0.0.1"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        #[cfg(not(windows))]
        let child = Command::new("sleep").arg("30").spawn().unwrap();
        launcher.game = Some(Game {
            child,
            texture: Some(texture),
            size: (640, 480),
            frame_seen: None,
            frame_shm: None,
            frame_seq: 0,
            frame_buf: Vec::new(),
            menu_slot: None,
            started: std::time::Instant::now(),
            no_frame_warned: false,
            applied_size: None,
            mouse: (-1, -1),
            mouse_down: [false; 3],
            keys_down: [false; 256],
        });
        launcher.fullscreen = true;
        launcher
    }

    /// One frame of the view of the game, with the pointer at a point.
    fn frame_with_pointer(ctx: &egui::Context, launcher: &mut Launcher, pointer: egui::Pos2) {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 720.0),
                )),
                events: vec![egui::Event::PointerMoved(pointer)],
                ..Default::default()
            },
            |ctx| launcher.draw_game(ctx),
        );
    }

    #[test]
    fn the_buttons_of_the_game_show_only_near_the_corner() {
        // The corner of the screen holds a small tab: the rest of the
        // picture is the game.
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(960.0, 680.0));
        let tab = corner_tab(screen);
        assert_eq!(tab.width(), 24.0);
        assert_eq!(tab.height(), 24.0);
        assert!(tab.contains(egui::pos2(948.0, 12.0)));
        assert!(!tab.contains(egui::pos2(680.0, 100.0)));
        assert!(!tab.contains(egui::pos2(640.0, 12.0)));
        assert!(!tab.contains(egui::pos2(948.0, 140.0)));

        let ctx = egui::Context::default();
        let mut launcher = launcher_with_game(&ctx);
        // The pointer is on the tab of the corner.
        frame_with_pointer(&ctx, &mut launcher, egui::pos2(1268.0, 12.0));
        // The buttons of the launcher are there, at the corner.
        assert!(
            ctx.memory(|memory| memory.area_rect(egui::Id::new("trivarda-game-controls")))
                .is_some(),
            "the buttons of the game show when the pointer is at the corner"
        );
        launcher.stop_game();
    }

    #[test]
    fn the_buttons_of_the_game_stay_away_from_the_picture() {
        // The pointer is in the middle of the picture: the buttons of the
        // launcher do not show, so the picture of the game is not covered.
        let ctx = egui::Context::default();
        let mut launcher = launcher_with_game(&ctx);
        frame_with_pointer(&ctx, &mut launcher, egui::pos2(640.0, 360.0));
        assert!(
            ctx.memory(|memory| memory.area_rect(egui::Id::new("trivarda-game-controls")))
                .is_none(),
            "the buttons of the launcher stay out of the picture of the game"
        );
        launcher.stop_game();
    }

}


