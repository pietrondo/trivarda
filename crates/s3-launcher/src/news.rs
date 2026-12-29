//! The notes of the release, in the launcher.
//!
//! The launcher says what the new version brings and what is still open,
//! in the language of the player: the notes live here and nowhere else.

/// The notes of the release: the English words and the Italian ones.
const NOTES: &[(&str, &str)] = &[
    (
        "A click outside the panel of the options closes it and reaches the game: clicking Campaign opens the campaign without closing the panel first.",
        "Un clic fuori dal pannello delle opzioni lo chiude e arriva al gioco: cliccando Campagna si apre la campagna senza dover chiudere prima il pannello.",
    ),
    (
        "The choice 16:9 uses the widest mode of the game (1024x768) and the launcher stretches the picture to fill the screen: no black bar on the right.",
        "La scelta 16:9 usa la modalità più larga del gioco (1024x768) e il launcher stende il quadro per riempire lo schermo: niente banda nera a destra.",
    ),
    (
        "The option \"Bigger pictures\" is now a live edge-aware upscaling of the enlarged picture: straight edges stay sharp and diagonals become smooth, with no restart.",
        "L'opzione \"Immagini più grandi\" è ora un upscaling che segue i contorni del quadro ingrandito: i bordi restano nitidi e le diagonali morbide, senza riavviare.",
    ),
    (
        "The language chosen for the game is respected even when another launcher or an old settings file wrote it.",
        "La lingua scelta per il gioco viene rispettata anche quando l'ha scritta un altro launcher o un vecchio file di impostazioni.",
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
