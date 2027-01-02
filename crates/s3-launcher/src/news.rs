//! The notes of the release, in the launcher.
//!
//! The launcher says what the new version brings and what is still open,
//! in the language of the player: the notes live here and nowhere else.

/// The notes of the release: the English words and the Italian ones.
const NOTES: &[(&str, &str)] = &[
    (
        "16:9 is now a native 1280x720 layout: the world area is 1048 px with a 232 px side panel, and the tutorial message no longer crashes.",
        "L'opzione 16:9 ora usa un layout nativo 1280x720: area del mondo di 1048 px con pannello laterale di 232 px, e il messaggio del tutorial non va più in crash.",
    ),
    (
        "\"Bigger pictures\" runs the full FSR 1 pipeline on the graphics card: EASU upscales the picture and RCAS sharpens it in a second pass.",
        "\"Immagini più grandi\" esegue l'intera pipeline FSR 1 sulla scheda grafica: EASU ingrandisce il quadro e RCAS lo nitidisce in un secondo passaggio.",
    ),
    (
        "Still open: Internet multiplayer, the battle at the enemy Guard Tower and the first objective of the scenarios.",
        "Ancora aperto: il multiplayer Internet, la battaglia alla Guard Tower nemica e il primo obiettivo degli scenari.",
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
