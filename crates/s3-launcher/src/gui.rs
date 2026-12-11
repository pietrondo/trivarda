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
use crate::i18n;
use crate::setup;
use crate::toolchain;

/// How many functions the translation takes on. More takes longer.
const MAX_FUNCTIONS: usize = 2000;

// The colours of the window: earth, brass and parchment.
const EARTH: egui::Color32 = egui::Color32::from_rgb(0x24, 0x1a, 0x11);
const PANEL: egui::Color32 = egui::Color32::from_rgb(0x33, 0x25, 0x18);
const EDGE: egui::Color32 = egui::Color32::from_rgb(0x6b, 0x4c, 0x2a);
const GOLD: egui::Color32 = egui::Color32::from_rgb(0xd9, 0xa4, 0x41);
const GOLD_LIGHT: egui::Color32 = egui::Color32::from_rgb(0xf0, 0xc5, 0x63);
const PARCHMENT: egui::Color32 = egui::Color32::from_rgb(0xf2, 0xe3, 0xc4);
const DARK: egui::Color32 = egui::Color32::from_rgb(0x2a, 0x1c, 0x10);
const DARKEST: egui::Color32 = egui::Color32::from_rgb(0x17, 0x10, 0x0a);
const LEAF: egui::Color32 = egui::Color32::from_rgb(0x7a, 0x9a, 0x4b);

/// What the work in the background sends to the window.
enum Message {
    Log(String),
    Done(String),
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
    picker: Option<Picker>,
    receiver: Option<Receiver<Message>>,
    sender: Sender<Message>,
    data_dir: PathBuf,
    settings: config::Settings,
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
    let mut visuals = ctx.style().visuals.clone();
    visuals.override_text_color = Some(PARCHMENT);
    visuals.panel_fill = EARTH;
    visuals.window_fill = PANEL;
    visuals.window_stroke = egui::Stroke::new(1.0, EDGE);
    visuals.extreme_bg_color = DARKEST;
    visuals.faint_bg_color = PANEL;
    visuals.hyperlink_color = GOLD_LIGHT;
    visuals.selection.bg_fill = GOLD;
    visuals.selection.stroke = egui::Stroke::new(1.0, GOLD_LIGHT);
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, EDGE);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, PARCHMENT);
    visuals.widgets.inactive.bg_fill = GOLD;
    visuals.widgets.inactive.weak_bg_fill = GOLD;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, EDGE);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, DARK);
    visuals.widgets.hovered.bg_fill = GOLD_LIGHT;
    visuals.widgets.hovered.weak_bg_fill = GOLD_LIGHT;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, GOLD_LIGHT);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, DARK);
    visuals.widgets.active.bg_fill = GOLD;
    visuals.widgets.active.weak_bg_fill = GOLD;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, GOLD_LIGHT);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, DARK);
    visuals.widgets.open.bg_fill = GOLD_LIGHT;
    visuals.widgets.open.weak_bg_fill = GOLD_LIGHT;
    visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0, EDGE);
    visuals.widgets.open.fg_stroke = egui::Stroke::new(1.0, DARK);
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
    ctx.set_style(style);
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
            picker: None,
            receiver: Some(receiver),
            sender,
            data_dir,
            settings,
        }
    }

    fn log(&mut self, line: impl Into<String>) {
        self.log.push_str(&line.into());
        self.log.push('\n');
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
                Message::Done(status) => {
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
        let working = i18n::t(&language, "gui_working").to_string();
        self.status = working;
        thread::spawn(move || {
            let _ = sender.send(Message::Log(
                i18n::t(&language, "gui_translating").to_string(),
            ));
            let progress_sender = sender.clone();
            let mut progress = |step: setup::Step| {
                let text = match step {
                    setup::Step::Progress(_value, text) => text,
                    setup::Step::Line(line) => line,
                };
                let _ = progress_sender.send(Message::Log(text));
            };
            match setup::run(&game, &data_dir, MAX_FUNCTIONS, &cargo, &mut progress) {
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
                    let done = i18n::t(&language, "gui_ready").to_string();
                    let _ = sender.send(Message::Done(done));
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
    fn play(&mut self) {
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
        let guest = self.data_dir.join("build/target/release/s3-guest");
        if !guest.is_file() {
            let message = i18n::t(&language, "gui_need_build").to_string();
            self.status = message;
            return;
        }
        let mut child = match Command::new(&guest)
            .arg(&game.exe)
            .current_dir(&game.root)
            .env("RECOMP_DATA_DIR", &self.data_dir)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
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
        let wait_language = language.clone();
        thread::spawn(move || {
            let _ = child.wait();
            let done = i18n::t(&wait_language, "gui_stopped").to_string();
            let _ = sender.send(Message::Done(done));
        });
        self.busy = true;
        self.building_since = Some(std::time::Instant::now());
        let message = i18n::t(&language, "gui_starting").to_string();
        self.status = message.clone();
        self.log(message);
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
        let log_label = tr("gui_log");
        let data_label = format!("{}: {}", tr("gui_data_dir"), self.data_dir.display());

        egui::TopBottomPanel::top("top")
            .frame(
                egui::Frame::new()
                    .fill(PANEL)
                    .inner_margin(egui::Margin::symmetric(16, 12)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    crest(ui);
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(tr("gui_title"))
                                .color(GOLD_LIGHT)
                                .size(28.0)
                                .strong(),
                        );
                        ui.label(egui::RichText::new(tagline).color(LEAF).size(13.0));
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
                egui::Frame::new()
                    .fill(PANEL)
                    .stroke(egui::Stroke::new(1.0, EDGE))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(14, 12))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(folder_label).color(GOLD));
                            ui.add(
                                egui::TextEdit::singleline(&mut self.folder)
                                    .desired_width(480.0)
                                    .hint_text("C:\\...\\Settlers 3 Ultimate"),
                            );
                            if ui.button(browse_label).clicked() {
                                self.picker = Some(Picker::new(Path::new(&self.folder)));
                            }
                        });
                    });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    let busy = self.busy;
                    let button = |ui: &mut egui::Ui, label: String| {
                        ui.add_sized(
                            [180.0, 42.0],
                            egui::Button::new(egui::RichText::new(label).strong()),
                        )
                    };
                    if button(ui, check_label).clicked() && !busy {
                        self.check();
                    }
                    if button(ui, translate_label).clicked() && !busy {
                        self.translate();
                    }
                    if button(ui, play_label).clicked() && !busy {
                        self.play();
                    }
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
                    ui.label(egui::RichText::new("•").color(LEAF).size(18.0));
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
                ui.add_space(8.0);
                ui.label(egui::RichText::new(log_label).color(GOLD).size(13.0));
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
                ui.label(egui::RichText::new(data_label).color(LEAF).size(12.0));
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
        self.draw(ctx);
    }
}

/// Opens the window of the launcher.
pub fn run(settings: config::Settings, data_dir: PathBuf) {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([960.0, 680.0]),
        ..Default::default()
    };
    let title = i18n::t(&settings.ui_language, "gui_title").to_string();
    eframe::run_native(&title, options, Box::new(move |_cc| {
        Ok(Box::new(Launcher::new(settings, data_dir)))
    }))
    .expect("the window of the launcher did not open");
}
