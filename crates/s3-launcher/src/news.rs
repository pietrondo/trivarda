//! The notes of the release, in the launcher.
//!
//! The launcher says what the new version brings and what is still open,
//! in the language of the player: the notes live here and nowhere else.

/// The notes of the release: the English words and the Italian ones.
const NOTES: &[(&str, &str)] = &[
    (
        "\"Bigger pictures\" runs the full FSR 1 pipeline on the graphics card: EASU upscales the picture and RCAS sharpens it in a second pass, so edges stay crisp at any window size.",
        "\"Immagini più grandi\" esegue l'intera pipeline FSR 1 sulla scheda grafica: EASU ingrandisce il quadro e RCAS lo nitidisce in un secondo passaggio, così i bordi restano definiti a qualsiasi dimensione della finestra.",
    ),
    (
        "Also new in 0.1.29: the Guide (F12) lists keys, bindings, options and files; LAN sessions accept a password; the launcher accepts the separate GOG patch.",
        "Novità anche nella 0.1.29: la Guida (F12) elenca tasti, comandi, opzioni e file; le sessioni LAN accettano una password; il launcher accetta la patch GOG separata.",
    ),
    (
        "Still open: Internet multiplayer, the native 16:9 layout, the battle at the enemy Guard Tower and the first objective of the scenarios.",
        "Ancora aperto: il multiplayer Internet, il layout nativo 16:9, la battaglia alla Guard Tower nemica e il primo obiettivo degli scenari.",
    ),
];

/// The notes of the release in the language of the player.
pub fn notes(language: &str) -> Vec<&'static str> {
    NOTES
        .iter()
        .map(|(english, italian)| {
            if language.starts_with("it") {
                *italian
            } else {
                *english
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_note_has_two_languages() {
        for (english, italian) in NOTES {
            assert!(!english.is_empty(), "a note has no English");
            assert!(!italian.is_empty(), "a note has no Italian");
        }
    }

    #[test]
    fn the_notes_come_in_the_language_of_the_player() {
        assert_eq!(notes("it").len(), NOTES.len());
        assert_eq!(notes("it")[0], NOTES[0].1);
        assert_eq!(notes("en")[0], NOTES[0].0);
    }
}
