mod draw;
mod frame;

use super::*;

/// The height of the toolbar of the window when the game is in a window.
const TOOLBAR_HEIGHT: f32 = 48.0;

/// The margin of the picture of the game in the window, on every side.
const PICTURE_MARGIN: f32 = 8.0;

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

impl Launcher {
    /// The scaling of the picture of the game: the choice of the player.
    ///
    /// The older versions had a wide screen switch that filled the screen
    /// with a stretched picture: it is in the file of the settings of
    /// those, and it does not count any more, or the choice of the player
    /// would have no effect.
    fn picture_scale(&self) -> &str {
        self.settings.screen_scale.as_str()
    }
}

#[cfg(test)]
mod scale_tests {
    use super::*;
    use crate::config::Settings;

    #[test]
    fn the_choice_of_the_player_counts_and_not_the_wide_screen_of_the_old_settings() {
        // The file of the settings of the older versions has the wide
        // screen switch: it does not count any more, or the choice of the
        // player would have no effect.
        let mut settings = Settings::default();
        settings.screen_scale = "fit".to_string();
        let launcher = Launcher::new(settings, std::path::PathBuf::new());
        assert_eq!(launcher.picture_scale(), "fit");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};
    use super::super::frame::game_rect;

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
            button_sent: None,
            overlay: Vec::new(),
            started: std::time::Instant::now(),
            no_frame_warned: false,
            applied_size: None,
            zoom: 1.0,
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
    fn f12_toggles_the_guide_over_the_game() {
        let ctx = egui::Context::default();
        let mut settings = config::Settings::default();
        settings.game_folder = "unused".into();
        settings.ui_language = "it".into();
        let mut launcher = Launcher::new(settings, std::env::temp_dir());
        launcher.game = Some(Game {
            child: sleeping_child(),
            texture: None,
            size: (640, 480),
            frame_seen: None,
            frame_shm: None,
            frame_seq: 0,
            frame_buf: Vec::new(),
            menu_slot: None,
            button_sent: None,
            overlay: Vec::new(),
            started: std::time::Instant::now(),
            no_frame_warned: false,
            applied_size: None,
            zoom: 1.0,
            mouse: (-1, -1),
            mouse_down: [false; 3],
            keys_down: [false; 256],
        });
        let run = |launcher: &mut Launcher, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(960.0, 680.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| launcher.draw_game(ctx),
            )
        };
        fn has_text(shape: &egui::Shape, label: &str) -> bool {
            match shape {
                egui::Shape::Text(text) => text.galley.text() == label,
                egui::Shape::Vec(children) => children.iter().any(|x| has_text(x, label)),
                _ => false,
            }
        }
        let f12 = || egui::Event::Key {
            key: egui::Key::F12,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        run(&mut launcher, vec![f12()]);
        let opened = run(&mut launcher, Vec::new());
        assert!(launcher.game_guide);
        assert!(opened.shapes.iter().any(|x| has_text(&x.shape, "Guida")));
        assert!(opened
            .shapes
            .iter()
            .any(|x| has_text(&x.shape, "Finestra e vista")));
        run(&mut launcher, vec![f12()]);
        let closed = run(&mut launcher, Vec::new());
        assert!(!launcher.game_guide);
        assert!(!closed
            .shapes
            .iter()
            .any(|x| has_text(&x.shape, "Finestra e vista")));
        launcher.stop_game();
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
        std::fs::create_dir_all(&data).expect("the folder of the test");
        let mut launcher = Launcher::new(settings, data.clone());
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
            menu_slot: Some((
                egui::Rect::from_min_max(egui::pos2(80.0, 372.0), egui::pos2(252.0, 400.0)),
                (800, 600),
            )),
            button_sent: None,
            overlay: Vec::new(),
            started: std::time::Instant::now(),
            no_frame_warned: false,
            applied_size: None,
            zoom: 1.0,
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
        run(&mut launcher, Vec::new());
        // The launcher does not draw the button: it tells the guest where
        // it is and what it says, and the guest draws it with the font of the
        // game.
        let input = std::fs::read_to_string(data.join("input.txt")).unwrap_or_default();
        assert!(
            input.contains("b 80 372 252 400 0 Optionen"),
            "the button of the menu is told to the guest: {input}"
        );
        let slot = egui::Rect::from_min_max(egui::pos2(80.0, 372.0), egui::pos2(252.0, 400.0));
        let available = egui::Rect::from_min_size(egui::pos2(4.0, 4.0), egui::vec2(952.0, 672.0));
        let (picture, _) = game_rect(available, (800, 600), "stretch", false);
        let button = game_menu::place(slot, picture, (800, 600)).center();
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
    fn a_click_outside_the_options_panel_closes_it() {
        let ctx = egui::Context::default();
        let mut settings = config::Settings::default();
        settings.game_folder = "unused".into();
        settings.ui_language = "en".into();
        let mut launcher = Launcher::new(settings, std::env::temp_dir());
        launcher.game = Some(Game {
            child: sleeping_child(),
            texture: None,
            size: (0, 0),
            frame_seen: None,
            frame_shm: None,
            frame_seq: 0,
            frame_buf: Vec::new(),
            menu_slot: None,
            button_sent: None,
            overlay: Vec::new(),
            started: std::time::Instant::now(),
            no_frame_warned: false,
            applied_size: None,
            zoom: 1.0,
            mouse: (-1, -1),
            mouse_down: [false; 3],
            keys_down: [false; 256],
        });
        launcher.game_options = true;
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let panel = super::super::settings::options_panel_rect(screen);
        let inside = egui::Event::PointerButton {
            pos: panel.center(),
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                events: vec![inside],
                ..Default::default()
            },
            |ctx| launcher.draw_game(ctx),
        );
        assert!(launcher.game_options, "a click inside the panel keeps it open");
        let outside = egui::Event::PointerButton {
            pos: egui::pos2(150.0, 85.0),
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                events: vec![outside],
                ..Default::default()
            },
            |ctx| launcher.draw_game(ctx),
        );
        assert!(!launcher.game_options, "a click on Campaign closes the panel");
        launcher.stop_game();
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
            button_sent: None,
            overlay: Vec::new(),
            started: std::time::Instant::now(),
            no_frame_warned: false,
            applied_size: None,
            zoom: 1.0,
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
            button_sent: None,
            overlay: Vec::new(),
            started: std::time::Instant::now(),
            no_frame_warned: false,
            applied_size: None,
            zoom: 1.0,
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
