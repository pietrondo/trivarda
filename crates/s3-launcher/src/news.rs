//! The notes of the release, in the launcher.
//!
//! The launcher says what the new version brings and what is still open,
//! in the language of the player: the notes live here and nowhere else.

/// The notes of the release: the English words and the Italian ones.
const NOTES: &[(&str, &str)] = &[
    (
        "The wide screen of 16:9 runs without a crash: the screen is 1280x720. The world of the game is still 4:3, with the black bar on the side.",
        "Lo schermo largo di 16:9 gira senza crash: lo schermo è 1280x720. Il mondo del gioco è ancora 4:3, con la barra nera a lato.",
    ),
    (
        "The game comes out of the installer of GOG without installing anything: the button \"Install from installer\" and the command \"install\".",
        "Il gioco esce dall'installer di GOG senza installare nulla: il bottone \"Installa dall'installer\" e il comando \"install\".",
    ),
    (
        "The markers of the building places are white, as in the original.",
        "I pallini dei posti di costruzione sono bianchi, come nell'originale.",
    ),
    (
        "The option \"Bigger pictures\" makes the pictures of your copy twice as big. The game draws them at the size of its own, so the land can look wrong: it is off by default.",
        "L'opzione \"Immagini più grandi\" raddoppia le immagini della tua copia. Il gioco le disegna alla sua misura, quindi il terreno può sembrare sbagliato: è spenta di default.",
    ),
    (
        "Still open: the texts of the game in the chosen language, the battle at the enemy Guard Tower and the first objective of the scenarios.",
        "Ancora aperto: i testi del gioco nella lingua scelta, la battaglia alla Guard Tower nemica e il primo obiettivo degli scenari.",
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
