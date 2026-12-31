use super::*;
use super::keys::{BINDABLE_TARGETS, key_name};

/// The panel of the options, in the middle of the screen.
///
/// The panel leaves room for the buttons of the launcher, that sit in
/// the corner on the right. It is tall enough to show the sections of
/// the options: the words of the game are long, and the section of the
/// sound has to be there without scrolling.
pub(super) fn options_panel_rect(screen: egui::Rect) -> egui::Rect {
    let width = 430.0f32.min(screen.width() - 24.0).max(240.0);
    let height = (screen.height() - 112.0).min(760.0).max(240.0);
    egui::Rect::from_center_size(screen.center(), egui::vec2(width, height))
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

/// The modes of the screen of the game: the mode the game starts with and
/// the key of the word for the player.
const GAME_RESOLUTIONS: [(&str, &str); 5] = [
    ("auto", "resolution_auto"),
    ("640x480", "resolution_640x480"),
    ("800x600", "resolution_800x600"),
    ("1024x768", "resolution_1024x768"),
    ("16:9", "resolution_16x9"),
];

impl Launcher {
    pub(super) fn draw_settings(&mut self, ui: &mut egui::Ui) {
        let language = self.language.clone();
        let tr = |key| i18n::t(&language, key);
        egui::CollapsingHeader::new(tr("settings")).show(ui, |ui| self.settings_controls(ui));
    }
    /// A choice of the panel, with the look of a button of the menu of
    /// the game: the box, the dark line around it and the light line
    /// inside.
    fn choice(ui: &mut egui::Ui, text: &str, selected: bool) -> bool {
        let response = ui.selectable_label(selected, text);
        game_menu::paint_choice(ui, response.rect, text, selected);
        response.clicked()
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
            for (value, text) in [("en", "English"), ("it", "Italiano")] {
                if Self::choice(ui, text, self.language == value) {
                    self.set_language(value);
                    changed = true;
                }
            }
        });
        ui.label(tr("game_language"));
        ui.horizontal_wrapped(|ui| {
            for (name, key) in GAME_LANGUAGES {
                let text = tr(key);
                if Self::choice(ui, text, self.settings.game_language == name) {
                    self.settings.game_language = name.to_string();
                    // "auto" is the language of the launcher: the game
                    // follows it until the player chooses another one.
                    self.settings.game_language_follows = name == "auto";
                    changed = true;
                }
            }
        });
        ui.label(tr("game_resolution"));
        ui.horizontal_wrapped(|ui| {
            for (value, key) in GAME_RESOLUTIONS {
                let text = tr(key);
                if Self::choice(ui, text, self.settings.game_resolution == value) {
                    self.settings.game_resolution = value.to_string();
                    changed = true;
                }
            }
        });
        ui.small(tr("game_resolution_note"));
        // The label and the choices on the same line: the panel is
        // short and every row of it counts.
        ui.horizontal(|ui| {
            ui.label(tr("game_speed"));
            for speed in 1..=5u8 {
                let text = format!("{speed}x");
                if Self::choice(ui, &text, self.settings.game_speed == speed) {
                    self.settings.game_speed = speed;
                    changed = true;
                    // The time of the game answers at once: the guest
                    // reads the speed while it runs.
                    self.write_input(&format!("s {speed}\n"));
                }
            }
        });
        ui.small(tr("game_speed_note"));
        ui.label(tr("screen_mode"));
        ui.horizontal(|ui| {
            for (value, key) in [("fullscreen", "mode_fullscreen"), ("windowed", "mode_windowed")] {
                let text = tr(key);
                if Self::choice(ui, text, self.settings.screen_mode == value) {
                    self.settings.screen_mode = value.to_string();
                    changed = true;
                    mode_changed = true;
                }
            }
        });
        ui.label(tr("graphics_scale"));
        ui.horizontal_wrapped(|ui| {
            // The wide screen: the picture fills the whole screen, with no
            // black band on the sides.
            for (value, key) in [
                ("original", "scale_original"),
                ("fit", "scale_fit"),
                ("stretch", "scale_stretch"),
            ] {
                let text = tr(key);
                if Self::choice(ui, text, self.settings.screen_scale == value) {
                    self.settings.screen_scale = value.to_string();
                    changed = true;
                }
            }
        });
        ui.small(tr("widescreen_note"));
        ui.label(tr("graphics_filter"));
        ui.horizontal_wrapped(|ui| {
            for (value, key) in [("sharp", "filter_sharp"), ("smooth", "filter_smooth")] {
                let text = tr(key);
                if Self::choice(ui, text, self.settings.screen_filter == value) {
                    self.settings.screen_filter = value.to_string();
                    changed = true;
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("bigger_pictures"));
            if ui
                .checkbox(&mut self.settings.bigger_pictures, "")
                .changed()
            {
                changed = true;
            }
            if ui
                .checkbox(&mut self.settings.skip_intro, tr("skip_intro"))
                .changed()
            {
                changed = true;
            }
            if ui
                .checkbox(&mut self.settings.alt_scroll_mode, tr("alt_scroll_mode"))
                .changed()
            {
                changed = true;
            }
        });
        ui.small(tr("bigger_pictures_note"));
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
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("scroll_speed"));
            let mut speed = self.settings.scroll_speed as i32;
            if ui.add(egui::Slider::new(&mut speed, 1..=10)).changed() {
                self.settings.scroll_speed = speed.clamp(1, 10) as u8;
                changed = true;
            }
            ui.label(tr("fog_speed"));
            let mut fog = self.settings.fog_speed as i32;
            if ui.add(egui::Slider::new(&mut fog, 1..=5)).changed() {
                self.settings.fog_speed = fog.clamp(1, 5) as u8;
                changed = true;
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.checkbox(&mut self.settings.build_help, tr("build_help")).changed() {
                changed = true;
            }
            if ui.checkbox(&mut self.settings.tips_and_tricks, tr("tips_and_tricks")).changed() {
                changed = true;
            }
        });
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
    /// The panel of the options, over the picture of the game.
    ///
    /// The panel is drawn here and not as a window of egui: it must be
    /// in the middle of the screen and never bigger than it, or the
    /// player loses the lines at the top and at the bottom.
    pub(super) fn draw_options(&mut self, ctx: &egui::Context) {
        let screen = ctx.screen_rect();
        let panel = options_panel_rect(screen);
        let width = panel.width();
        let height = panel.height();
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
        // The light line inside the panel: the frame of the buttons of
        // the game.
        let frame = egui::Rect::from_min_size(
            panel.min + egui::vec2(1.0, 1.0),
            panel.size() - egui::vec2(2.0, 2.0),
        );
        painter.rect_stroke(
            frame,
            0.0,
            egui::Stroke::new(1.0, game_menu::LIGHT),
            egui::StrokeKind::Inside,
        );
        // The dark line under the title of the panel.
        painter.rect_stroke(
            egui::Rect::from_min_max(
                egui::pos2(title.left(), title.bottom() - 1.0),
                egui::pos2(title.right(), title.bottom()),
            ),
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
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
