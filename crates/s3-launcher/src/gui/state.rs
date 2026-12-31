use super::*;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::thread;

use crate::copy;
use crate::toolchain;
use super::frame::frame_path;

impl Launcher {
    pub(super) fn new(settings: config::Settings, data_dir: PathBuf) -> Launcher {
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
    pub(super) fn log(&mut self, line: impl Into<String>) {
        const MAX_LOG_BYTES: usize = 256 * 1024;
        let line = line.into();
        self.log.push_str(&line);
        self.log.push('\n');
        if self.log.len() > MAX_LOG_BYTES {
            let cut = self.log.len() - MAX_LOG_BYTES;
            let start = self.log[cut..].find('\n').map_or(cut, |pos| cut + pos + 1);
            self.log.drain(..start);
        }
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
    pub(super) fn log_file(&self) -> PathBuf {
        self.data_dir.join("logs").join("trivarda.log")
    }
    /// The language of the launcher is also the language of the game.
    ///
    /// The player chooses the language of the game in the options; when
    /// it follows the language of the launcher, it follows it there too.
    pub(super) fn set_language(&mut self, language: &str) {
        self.language = language.to_string();
        if self.settings.game_language_follows {
            self.settings.game_language = config::game_language_of(language);
        }
        self.save();
    }
    /// The language the game speaks: the one of the launcher, unless the
    /// player chose another one for the game in the options.
    pub(super) fn game_language(&self) -> String {
        let mut settings = config::Settings::default();
        settings.ui_language = self.language.clone();
        settings.game_language = self.settings.game_language.clone();
        settings.game_language_follows = self.settings.game_language_follows;
        settings.effective_game_language()
    }
    /// Keeps the settings on the disk.
    pub(super) fn save(&mut self) {
        self.settings.ui_language = self.language.clone();
        self.settings.game_folder = self.folder.clone();
        let path = self.data_dir.join("settings.toml");
        if let Err(error) = self.settings.save(&path) {
            self.log(error);
        }
    }
    /// Reads what the background work says.
    pub(super) fn drain(&mut self) {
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
    pub(super) fn check(&mut self) {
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
    pub(super) fn translate(&mut self) {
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
    pub(super) fn play(&mut self, ctx: &egui::Context) {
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
        // The guest reads the file of the input from its beginning: the
        // lines of the last sessions would come again, the button of the
        // menu among them. The file starts with the game, with the line
        // that tells the guest the launcher paints the words of the game.
        let _ = std::fs::write(super::frame::input_path(&self.data_dir), "o\n");
        let mut command = Command::new(&guest);
        command
            .arg(&game.exe)
            .current_dir(&game.root)
            .env("RECOMP_DATA_DIR", &self.data_dir)
            .env("TRIVARDA_GAME_LANGUAGE", self.game_language())
            .env("TRIVARDA_GAME_RESOLUTION", &self.settings.game_resolution)
            .env("TRIVARDA_GAME_SPEED", self.settings.game_speed.to_string())
            .env("RECOMP_AUDIO_VOLUME", self.settings.effective_audio_volume().to_string())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if self.settings.game_resolution.eq_ignore_ascii_case("16:9") {
            command.env("TRIVARDA_NATIVE_WIDE", "1");
        }
        if self.settings.skip_intro {
            command.env("TRIVARDA_SKIP_INTRO", "1");
        }
        if self.settings.alt_scroll_mode {
            command.env("TRIVARDA_SCROLL_MODE", "1");
        }
        command.env("TRIVARDA_SCROLL_SPEED", self.settings.scroll_speed.clamp(1, 10).to_string());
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
            button_sent: None,
            overlay: Vec::new(),
            edge: egui::Color32::BLACK,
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
    pub(super) fn set_fullscreen(&mut self, ctx: &egui::Context, on: bool) {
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
    /// Stops the game, if it runs.
    pub(super) fn stop_game(&mut self) {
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
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_of_the_launcher_is_the_language_of_the_game() {
        // The player chooses the language of the launcher and expects the
        // game to speak it too.
        let mut settings = config::Settings::default();
        settings.ui_language = "en".into();
        let mut launcher = Launcher::new(settings, std::env::temp_dir());
        launcher.language = "en".into();
        launcher.set_language("it");
        assert_eq!(launcher.language, "it");
        assert_eq!(launcher.game_language(), "Italian");
        // A language the player chose for the game in the options is kept.
        launcher.settings.game_language = "German".into();
        launcher.settings.game_language_follows = false;
        launcher.set_language("en");
        assert_eq!(launcher.game_language(), "German");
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
}
