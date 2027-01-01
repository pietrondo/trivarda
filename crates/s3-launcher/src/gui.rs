//! The window of the launcher.
//!
//! The player chooses the folder of the game, the launcher checks the copy,
//! translates it, builds it and starts it. Nothing of the game is shipped:
//! the copy is read where the player has it.

mod brand;
mod frame;
mod game;
mod guide;
mod keys;
mod palette;
mod settings;
mod state;
mod window;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};

use eframe::egui;

use crate::config;
use crate::game_menu;
use crate::i18n;
use crate::installer;
use crate::setup;

use brand::logo_texture;
use palette::theme;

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
    /// The free place of the menu of the game, in the pixels of the
    /// game, and the size of the picture it was measured on.
    menu_slot: Option<(egui::Rect, (usize, usize))>,
    /// The button of the launcher the last time the guest was told about it.
    button_sent: Option<String>,
    /// The words of the game, painted by the launcher at the size of the
    /// window: the guest writes them down instead of painting them.
    overlay: Vec<(i32, i32, i32, u32, egui::Color32, String)>,
    /// Launcher camera zoom multiplier (`1.0..=3.0`, adjusted with Ctrl+wheel or Ctrl+0).
    zoom: f32,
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
    game_guide: bool,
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

impl Launcher {
    /// Lays the game out of the installer the player gave.
    pub(super) fn install(&mut self) {
        let path = PathBuf::from(self.folder.trim());
        let Some((setup, patch)) = installer::installer_for(&path) else {
            let message = i18n::t(&self.language, "gui_no_installer").to_string();
            self.status = message.clone();
            self.log(message);
            return;
        };
        // The game is laid out in the data folder of the launcher, and the
        // field of the folder points there from now on.
        let root = installer::folder_of(&setup, &self.data_dir);
        let language = self.language.clone();
        let sender = self.sender.clone();
        self.busy = true;
        self.folder = root.display().to_string();
        self.save();
        self.status = i18n::t(&language, "gui_installing").to_string();
        std::thread::spawn(move || {
            let result = installer::extract(&setup, &root).and_then(|mut report| {
                if let Some(patch) = &patch {
                    report.patched = crate::patch::apply(patch, &root)?;
                }
                Ok(report)
            });
            match result {
                Ok(report) => {
                    let _ = sender.send(Message::Log(
                        i18n::t(&language, "gui_installed")
                            .replace("{}", &report.root.display().to_string()),
                    ));
                    let _ = sender.send(Message::Done(i18n::t(&language, "gui_ready").to_string()));
                }
                Err(error) => {
                    let _ = sender.send(Message::Log(error.clone()));
                    let _ = sender.send(Message::Done(error));
                }
            }
        });
    }
}

/// Opens the window of the launcher.
pub fn run(settings: config::Settings, data_dir: PathBuf, play: bool) {
    // The window of the launcher wears the mode the player chose: the
    // choice is saved, so it is still there the next time the launcher
    // opens.
    let fullscreen = settings.screen_mode != "windowed";
    let mut viewport = egui::ViewportBuilder::default().with_inner_size([960.0, 680.0]);
    if fullscreen {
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
        launcher.fullscreen = fullscreen;
        if play {
            launcher.play(&cc.egui_ctx);
        }
        Ok(Box::new(launcher))
    }))
    .expect("the window of the launcher did not open");
}
