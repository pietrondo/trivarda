//! The notes of the release, in the launcher.
//!
//! The launcher says what the new version brings and what is still open,
//! in the language of the player: the notes live here and nowhere else.

/// The notes of the release: the English words and the Italian ones.
const NOTES: &[(&str, &str)] = &[
    (
        "Typing works in the game: the player name and the serial field accept input. On Linux the guest reads the GOG copy's SingleNumber from regs.cmd, so Single Player no longer asks for the serial.",
        "La digitazione funziona nel gioco: il nome del giocatore e il campo del seriale accettano input. Su Linux il guest legge SingleNumber dal regs.cmd della copia GOG, così il Giocatore Singolo non chiede più il seriale.",
    ),
    (
        "The launcher log records the session (version, platform, game hash, folders) and says clearly whether the game closed normally or stopped, with its exit code.",
        "Il log del launcher registra la sessione (versione, piattaforma, hash del gioco, cartelle) e dice chiaramente se il gioco si è chiuso normalmente o si è fermato, con il codice di uscita.",
    ),
    (
        "LAN multiplayer works between Trivarda instances: hosts are found on the local network, players join the lobby, mark ready and enter the map together.",
        "Il multiplayer LAN funziona tra istanze Trivarda: gli host si trovano sulla rete locale, i giocatori entrano nella lobby, segnano pronto e partono insieme sulla mappa.",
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
