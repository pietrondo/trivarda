//! The notes of the release, in the launcher.
//!
//! The launcher says what the new version brings and what is still open,
//! in the language of the player: the notes live here and nowhere else.

/// The notes of the release: the English words and the Italian ones.
const NOTES: &[(&str, &str)] = &[
    (
        "The 16:9 setting keeps using the widest mode stretched: the experimental native wide layout is off again because it crashed the tutorial message.",
        "L'opzione 16:9 continua a usare la modalità più larga stesa: il layout largo nativo sperimentale è di nuovo disattivato perché faceva crashare il messaggio del tutorial.",
    ),
    (
        "The recruitment panel was verified on the fresh tutorial: orders and trained soldiers show up; local derived pictures stay in your data folder.",
        "Il pannello del reclutamento è stato verificato sul tutorial fresco: ordini e soldati addestrati compaiono; le immagini derivate in locale restano nella tua cartella dati.",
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
