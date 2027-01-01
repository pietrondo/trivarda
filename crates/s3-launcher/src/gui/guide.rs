//! The guide of the game: the panel the player opens while playing.
//!
//! It gathers the keys, the options and the places of the files in one
//! place. The buttons of the launcher, F12 or the Guide button open it.

use super::*;

fn tr<'a>(language: &str, english: &'a str, italian: &'a str) -> &'a str {
    if language.starts_with("it") {
        italian
    } else {
        english
    }
}

impl Launcher {
    /// The sections of the guide: a title and the lines under it.
    fn guide_sections(&self) -> Vec<(String, Vec<String>)> {
        let language = self.language.as_str();
        let mut sections: Vec<(String, Vec<String>)> = Vec::new();

        let mut view = Vec::new();
        view.push(tr(
            language,
            "F11: fullscreen or window.",
            "F11: schermo intero o finestra.",
        ).to_string());
        view.push(tr(
            language,
            "Ctrl + mouse wheel: zoom the picture from 1.0x to 3.0x. Ctrl+0 resets it.",
            "Ctrl + rotella: ingrandisce il quadro da 1.0x a 3.0x. Ctrl+0 lo azzera.",
        ).to_string());
        view.push(tr(
            language,
            "Mouse wheel: scroll the map.",
            "Rotella del mouse: scorre la mappa.",
        ).to_string());
        view.push(tr(
            language,
            "Toolbar or the corner tab: Stop, Back, Options and Guide. F12 opens or closes this guide.",
            "Barra o scheda nell'angolo: Ferma, Indietro, Opzioni e Guida. F12 apre o chiude questa guida.",
        ).to_string());
        sections.push((tr(language, "Window and view", "Finestra e vista").to_string(), view));

        let mut game = Vec::new();
        game.push(tr(
            language,
            "Left click: select a settler, a building or a group.",
            "Tasto sinistro: seleziona un colono, un edificio o un gruppo.",
        ).to_string());
        game.push(tr(
            language,
            "Right click: send, build or attack.",
            "Tasto destro: invia, costruisce o attacca.",
        ).to_string());
        game.push(tr(
            language,
            "Drag with the left button: select several units.",
            "Trascina col tasto sinistro: seleziona più unità.",
        ).to_string());
        game.push(tr(
            language,
            "Camera: the arrow keys, the edges of the screen or your remapped keys.",
            "Camera: frecce, bordi dello schermo o i tasti rimappati.",
        ).to_string());
        for (label_key, target) in super::keys::BINDABLE_TARGETS {
            let assigned = self
                .settings
                .controls
                .iter()
                .find(|(_, guest)| guest.as_str() == *target)
                .map(|(host, _)| host.as_str())
                .unwrap_or(*target);
            game.push(format!("{}: {}", i18n::t(language, label_key), assigned));
        }
        game.push(tr(
            language,
            "The keys can be changed in Options > Controls and gamepad.",
            "I tasti si cambiano in Opzioni > Comandi e gamepad.",
        ).to_string());
        sections.push((tr(language, "In the game", "Nel gioco").to_string(), game));

        let mut options = Vec::new();
        options.push(tr(
            language,
            "Speed of the game (1x-5x) applies at once; resolution and language of the game at the next start.",
            "La velocità del gioco (1x-5x) vale subito; risoluzione e lingua del gioco al prossimo avvio.",
        ).to_string());
        options.push(tr(
            language,
            "Bigger pictures: GPU upscale with FSR 1 EASU. Image filter: Sharp or Smooth.",
            "Immagini più grandi: ingrandimento GPU con FSR 1 EASU. Filtro immagine: Nitido o Morbido.",
        ).to_string());
        options.push(tr(
            language,
            "Scroll speed, fog speed, build help, tips & tricks, skip intro videos, alternate scroll mode, sound volume and mute, gamepad.",
            "Velocità scroll, velocità nebbia, aiuto costruzione, consigli, salta video introduttivi, scroll alternativo, volume e muto, gamepad.",
        ).to_string());
        options.push(format!(
            "{}: {}",
            tr(language, "Saves", "Salvataggi"),
            self.data_dir.join("saves").display()
        ));
        options.push(format!(
            "{}: {}",
            tr(language, "Automatic save backups (latest 5)", "Backup automatici (ultimi 5)"),
            self.data_dir.join("saves").join("backups").display()
        ));
        options.push(format!(
            "{}: {}",
            tr(language, "Log file", "File di log"),
            self.log_file().display()
        ));
        options.push(format!(
            "{}: {}",
            tr(language, "Settings", "Impostazioni"),
            self.data_dir.join("settings.toml").display()
        ));
        sections.push((tr(language, "Options and files", "Opzioni e file").to_string(), options));

        let mut lan = Vec::new();
        lan.push(tr(
            language,
            "In the game choose Multi-player Game: LAN.",
            "Nel gioco scegli Multigiocatore: LAN.",
        ).to_string());
        lan.push(tr(
            language,
            "One player hosts the session; the others find it on the same local network, join, mark ready and the host starts.",
            "Un giocatore ospita la sessione; gli altri la trovano nella stessa rete locale, entrano, segnano pronto e l'host avvia.",
        ).to_string());
        lan.push(tr(
            language,
            "Discovery uses UDP port 46460 and the session uses TCP: allow Trivarda through the firewall.",
            "La scoperta usa la porta UDP 46460 e la sessione usa TCP: consenti Trivarda nel firewall.",
        ).to_string());
        lan.push(tr(
            language,
            "LAN sessions can have a password; Internet multiplayer is not supported.",
            "Le sessioni LAN possono avere una password; il multiplayer Internet non è supportato.",
        ).to_string());
        sections.push((tr(language, "Multiplayer on the LAN", "Multiplayer in LAN").to_string(), lan));

        let mut help = Vec::new();
        help.push(tr(
            language,
            "If the game stops, send the log file with the exit code it reports.",
            "Se il gioco si ferma, invia il file di log con il codice di uscita che riporta.",
        ).to_string());
        help.push(tr(
            language,
            "If no picture arrives for 20 seconds, the launcher writes it in the log.",
            "Se non arriva nessun quadro per 20 secondi, il launcher lo scrive nel log.",
        ).to_string());
        sections.push((tr(language, "If something does not work", "Se qualcosa non va").to_string(), help));

        sections
    }

    /// The panel of the guide, over the picture of the game.
    pub(super) fn draw_guide(&mut self, ctx: &egui::Context) {
        let title = i18n::t(&self.language, "game_guide").to_string();
        let (panel, close) = super::settings::panel_frame(ctx, "trivarda-guide-frame", &title);
        let height = panel.height();
        let width = panel.width();
        let area = egui::Rect::from_min_size(
            egui::pos2(panel.left() + 8.0, panel.top() + 40.0),
            egui::vec2(width - 16.0, height - 48.0),
        );
        let sections = self.guide_sections();
        egui::Area::new(egui::Id::new("trivarda-game-guide"))
            .fixed_pos(area.min)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.set_width(area.width());
                ui.set_max_height(area.height());
                egui::ScrollArea::vertical()
                    .max_height(area.height())
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (heading, lines) in &sections {
                            ui.strong(heading);
                            for line in lines {
                                ui.label(line);
                            }
                            ui.separator();
                        }
                    });
            });
        // A click on the X closes the panel.
        if ctx.input(|input| input.pointer.any_released()) {
            if let Some(pos) = ctx.input(|input| input.pointer.hover_pos()) {
                if close.contains(pos) {
                    self.game_guide = false;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guide_has_words_in_both_languages() {
        let mut launcher = Launcher::new(config::Settings::default(), std::env::temp_dir());
        launcher.language = "en".into();
        let english = launcher.guide_sections();
        launcher.language = "it".into();
        let italian = launcher.guide_sections();
        assert!(!english.is_empty());
        assert_eq!(english.len(), italian.len());
        for ((title_en, lines_en), (title_it, lines_it)) in english.iter().zip(&italian) {
            assert!(!title_en.is_empty() && !title_it.is_empty());
            assert!(!lines_en.is_empty());
            assert_eq!(lines_en.len(), lines_it.len());
            assert_ne!(title_en, title_it);
            for (en, it) in lines_en.iter().zip(lines_it) {
                assert!(!en.is_empty() && !it.is_empty());
                assert_ne!(en, it);
            }
        }
    }
}
