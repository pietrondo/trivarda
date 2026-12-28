use super::*;
use std::thread;

use crate::toolchain;

use super::brand::{crest, show_logo};
use super::palette::*;

/// The width of the field of the folder of the game.
///
/// The field takes the room that is left and no more, so that the
/// Browse button always stays on the screen.
fn folder_width(available: f32) -> f32 {
    (available - 136.0).clamp(60.0, 530.0).min(available.max(60.0))
}

impl Launcher {
    /// The window of the launcher.
    pub(super) fn draw(&mut self, ctx: &egui::Context) {
        let language = self.language.clone();
        let tr = move |key: &str| i18n::t(&language, key).to_string();
        let folder_label = tr("gui_folder");
        let browse_label = tr("gui_browse");
        let install_label = tr("gui_install");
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
                            // The field takes the room that is left and no
                            // more: the Browse button stays on the screen.
                            let width = folder_width(available);
                            let field = ui.add(
                                egui::TextEdit::singleline(&mut self.folder)
                                    .desired_width(width)
                                    .hint_text("C:\\...\\Settlers 3 Ultimate"),
                            );
                            // The folder the player types is kept for the
                            // next time the launcher opens.
                            if field.lost_focus() {
                                self.save();
                            }
                            if ui.button(browse_label).clicked() {
                                self.picker = Some(Picker::new(Path::new(&self.folder)));
                            }
                        });
                    });
                ui.add_space(12.0);
                ui.add_enabled_ui(!self.busy, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(install_label).clicked() {
                            self.save();
                            self.install();
                        }
                        if play_button(ui, play_label).clicked() {
                            self.save();
                            self.play(ui.ctx());
                        }
                        if ui.button(check_label).clicked() {
                            self.save();
                            self.check();
                        }
                        if ui.button(translate_label).clicked() {
                            self.save();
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
                // What the new version brings, and what is still open.
                egui::CollapsingHeader::new(tr("gui_news")).show(ui, |ui| {
                    for line in crate::news::notes(&self.language) {
                        ui.label(egui::RichText::new(line).color(PARCHMENT).size(13.0));
                    }
                });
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
        // The escape key closes the browser of the folders.
        if self.picker.is_some() && ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.picker = None;
        }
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
                            if ui.button(tr("gui_parent")).clicked() {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_field_of_the_folder_leaves_the_room_for_the_browse_button() {
        // A wide window: the field stops at its own size.
        assert_eq!(folder_width(900.0), 530.0);
        // A narrow window: the field takes only the room that is left,
        // so that the Browse button stays on the screen.
        assert!(folder_width(300.0) <= 200.0);
        assert!(folder_width(150.0) <= 150.0);
    }
}
