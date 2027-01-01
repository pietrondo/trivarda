//! The notes of the release, in the launcher.
//!
//! The launcher says what the new version brings and what is still open,
//! in the language of the player: the notes live here and nowhere else.

/// The notes of the release: the English words and the Italian ones.
const NOTES: &[(&str, &str)] = &[
    (
        "The launcher accepts a separate GOG patch with the setup, or the folder holding both, and writes its v3 metadata over the copy it laid out.",
        "Il launcher accetta la patch GOG separata insieme al setup, o la cartella che contiene entrambi, e scrive i suoi metadati v3 sulla copia che ha preparato.",
    ),
    (
        "A new Guide (F12, or the Guide button) shows the keys, the zoom, the current bindings, the options, the files and the LAN steps while playing.",
        "Una nuova Guida (F12, o il pulsante Guida) mostra tasti, zoom, comandi attuali, opzioni, file e passi per la LAN mentre si gioca.",
    ),
    (
        "\"Bigger pictures\" now upscales on the graphics card with FSR 1 EASU: straight edges stay sharp, diagonals smooth, at any window size.",
        "\"Immagini più grandi\" ora ingrandisce sulla scheda grafica con FSR 1 EASU: bordi nitidi, diagonali morbide, a qualsiasi dimensione della finestra.",
    ),
    (
        "LAN sessions can have a password. Still open: Internet multiplayer, the native 16:9 layout, the battle at the enemy Guard Tower and the first objective of the scenarios.",
        "Le sessioni LAN possono avere una password. Ancora aperto: il multiplayer Internet, il layout nativo 16:9, la battaglia alla Guard Tower nemica e il primo obiettivo degli scenari.",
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
