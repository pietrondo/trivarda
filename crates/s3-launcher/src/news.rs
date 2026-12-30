//! The notes of the release, in the launcher.
//!
//! The launcher says what the new version brings and what is still open,
//! in the language of the player: the notes live here and nowhere else.

/// The notes of the release: the English words and the Italian ones.
const NOTES: &[(&str, &str)] = &[
    (
        "The picture of the game keeps its shape on a wide screen: it is not stretched any more, so the frame of the game and its interface are not bent, and the sides of the window take the colour of the frame of the game.",
        "Il quadro del gioco mantiene la sua forma su uno schermo largo: non è più steso, così la cornice del gioco e la sua interfaccia non si deformano, e i lati della finestra prendono il colore della cornice del gioco.",
    ),
    (
        "The speed of the game answers at once: the player changes it in the panel of the options and the time of the game follows, with no restart.",
        "La velocità del gioco risponde subito: il giocatore la cambia nel pannello delle opzioni e il tempo del gioco segue, senza riavviare.",
    ),
    (
        "The button of the launcher goes away with the menu of the game: it stays no more on the screens that the game draws only once.",
        "Il pulsante del launcher va via con il menu del gioco: non resta più sulle schermate che il gioco disegna una volta sola.",
    ),
    (
        "The option \"Bigger pictures\" is now a live edge-aware upscaling of the enlarged picture: straight edges stay sharp and diagonals become smooth, with no restart.",
        "L'opzione \"Immagini più grandi\" è ora un upscaling che segue i contorni del quadro ingrandito: i bordi restano nitidi e le diagonali morbide, senza riavviare.",
    ),
    (
        "Still open: the native 16:9 layout, the battle at the enemy Guard Tower and the first objective of the scenarios.",
        "Ancora aperto: il layout nativo 16:9, la battaglia alla Guard Tower nemica e il primo obiettivo degli scenari.",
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
