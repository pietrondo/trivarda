//! The words of the launcher, in English and Italian.

/// The key, the English words, the Italian words.
const WORDS: &[(&str, &str, &str)] = &[
    (
        "not_found",
        "No copy of The Settlers 3 was found. Give the game folder as an argument.",
        "Nessuna copia di The Settlers 3 trovata. Passa la cartella del gioco come argomento.",
    ),
    ("copy_at", "Copy of the game: {}", "Copia del gioco: {}"),
    ("sha", "S3.EXE sha256: {}", "S3.EXE sha256: {}"),
    (
        "known_build",
        "This build is the one the recompiler knows.",
        "Questa e la versione che il recompilatore conosce.",
    ),
    (
        "unknown_build",
        "This build has not been checked yet. The translation may be wrong.",
        "Questa versione non e ancora stata controllata. La traduzione potrebbe essere sbagliata.",
    ),
    (
        "size",
        "Size of the game program: {}",
        "Dimensione del programma del gioco: {}",
    ),
    ("blocks", "Basic blocks: {}", "Blocchi di base: {}"),
    ("languages", "Languages in this copy: {}", "Lingue in questa copia: {}"),
    (
        "translated",
        "Translated: {} functions, {} instructions, {} not translated yet.",
        "Tradotto: {} funzioni, {} istruzioni, {} non ancora tradotte.",
    ),
    (
        "built",
        "The translated game is built: {}",
        "Il gioco tradotto e compilato: {}",
    ),
    (
        "build_failed",
        "Compilation failed. See the build log for the error.",
        "La compilazione non è riuscita. Consulta il registro per vedere l’errore.",
    ),
    ("home", "The home page is written here: {}", "La pagina iniziale e qui: {}"),
    (
        "running",
        "Starting the translated game.",
        "Avvio del gioco tradotto.",
    ),
    ("data_dir", "Data folder: {}", "Cartella dei dati: {}"),
    ("ui_language", "Launcher language: {}", "Lingua del launcher: {}"),
    ("gui_title", "Trivarda", "Trivarda"),
    ("gui_folder", "Folder of the game", "Cartella del gioco"),
    ("gui_browse", "Browse...", "Sfoglia..."),
    (
        "gui_install",
        "Install from installer",
        "Installa dall'installer",
    ),
    (
        "gui_installing",
        "Laying the game out of the installer",
        "Sto mettendo il gioco in ordine dall'installer",
    ),
    (
        "gui_installed",
        "The game is laid out in {}",
        "Il gioco è in ordine in {}",
    ),
    (
        "gui_no_installer",
        "That is not an installer of the game.",
        "Quello non è un installer del gioco.",
    ),
    (
        "installed",
        "The game is laid out",
        "Il gioco è in ordine",
    ),
    ("gui_check", "Check the copy", "Controlla la copia"),
    ("gui_translate", "Translate and build", "Traduci e compila"),
    ("gui_play", "Play", "Gioca"),
    ("gui_language", "Language", "Lingua"),
    ("settings", "Settings", "Impostazioni"),
    ("game_options", "Options", "Opzioni"),
    ("options_graphics_language", "Graphics and language", "Grafica e lingua"),
    ("options_audio", "Audio", "Audio"),
    ("audio_volume", "Sound volume", "Volume audio"),
    ("audio_mute", "Mute sound", "Disattiva audio"),
    ("screen_mode", "Window mode", "Modalità schermo"),
    ("mode_fullscreen", "Fullscreen", "Schermo intero"),
    ("mode_windowed", "Windowed", "Finestra"),
    ("launcher_language", "Launcher language", "Lingua del launcher"),
    ("game_language", "Language of the game", "Lingua del gioco"),
    ("game_language_note", "Set before launching. The game speaks the language of the launcher, or the one you choose here, with the texts of your copy.", "Da impostare prima di giocare. Il gioco parla la lingua del launcher, o quella scelta qui, con i testi della copia."),
    ("graphics_scale", "Image size", "Dimensione immagine"),
    ("scale_original", "Original size", "Dimensione originale"),
    ("scale_fit", "Fit to window", "Adatta alla finestra"),
    ("scale_stretch", "Fill the screen", "Riempie lo schermo"),
    ("graphics_filter", "Image filter", "Filtro immagine"),
    ("game_resolution", "Resolution of the game", "Risoluzione del gioco"),
    (
        "game_resolution_note",
        "Set before launching: the game reads the resolution when it starts. With F1 the game changes the mode by itself.",
        "Da impostare prima di giocare: il gioco legge la risoluzione quando parte. Con l'F1 il gioco cambia la modalità da solo.",
    ),
    ("game_speed", "Speed of the game", "Velocità del gioco"),
    (
        "game_speed_note",
        "Set before the next start.",
        "Da impostare prima della prossima partenza.",
    ),
    ("resolution_auto", "Automatic", "Automatica"),
    ("resolution_640x480", "640x480", "640x480"),
    ("resolution_800x600", "800x600", "800x600"),
    ("resolution_1024x768", "1024x768", "1024x768"),
    ("resolution_16x9", "16:9", "16:9"),
    ("lang_auto", "The language of the launcher", "La lingua del launcher"),
    ("lang_english", "English", "Inglese"),
    ("lang_german", "German", "Tedesco"),
    ("lang_french", "French", "Francese"),
    ("lang_italian", "Italian", "Italiano"),
    ("lang_spanish", "Spanish", "Spagnolo"),
    ("lang_polish", "Polish", "Polacco"),
    ("widescreen_check", "Fill the whole screen", "Riempie tutto lo schermo"),
    ("widescreen_note", "The picture of the game keeps its shape: the game of 1998 has no 16:9 of its own, and the sides of the window take the colour of its frame.", "Il quadro del gioco mantiene la sua forma: il gioco del 1998 non ha un 16:9 suo, e i lati della finestra prendono il colore della sua cornice."),
    ("bigger_pictures", "Bigger pictures (upscaling)", "Immagini più grandi (upscaling)"),
    (
        "bigger_pictures_note",
        "When the window is bigger than the picture of the game, the graphics card upscales it with FSR 1 EASU (edge-adaptive spatial upsampling): straight edges stay sharp and diagonals stay smooth. It applies at once.",
        "Quando la finestra è più grande del quadro del gioco, la scheda grafica lo ingrandisce con FSR 1 EASU (upsampling spaziale adattivo ai bordi): i bordi restano nitidi e le diagonali morbide. Si vede subito.",
    ),
    ("skip_intro", "Skip intro videos", "Salta video introduttivi"),
    ("alt_scroll_mode", "Alt scroll mode", "Scroll alternativo"),
    ("scroll_speed", "Scroll speed", "Velocità scroll"),
    ("fog_speed", "Fog speed", "Velocità nebbia"),
    ("build_help", "Build help", "Aiuto costruzione"),
    ("tips_and_tricks", "Tips & tricks", "Consigli"),
    (
        "skip_intro_note",
        "Sets the game's native Intro registry value to 0 on launch.",
        "Imposta a 0 la chiave nativa Intro del gioco all'avvio.",
    ),
    ("filter_sharp", "Sharp", "Nitido"),
    ("filter_smooth", "Smooth", "Morbido"),
    ("options_controls", "Controls and gamepad", "Comandi e gamepad"),
    ("gamepad_enable", "Enable gamepad", "Abilita gamepad"),
    ("gamepad_note", "Left stick moves cursor, A/B click, D-pad scrolls camera, LB/RB wheel, Start opens menu.", "Stick sinistro muove il cursore, A/B cliccano, D-pad sposta la camera, LB/RB rotella, Start apre il menu."),
    ("controls_remap_hint", "Press a key to assign, or Esc to cancel.", "Premi un tasto da assegnare, o Esc per annullare."),
    ("controls_wasd", "WASD camera", "Camera WASD"),
    ("controls_reset", "Reset defaults", "Ripristina predefiniti"),
    ("bind_cam_up", "Camera up", "Camera su"),
    ("bind_cam_down", "Camera down", "Camera giù"),
    ("bind_cam_left", "Camera left", "Camera sinistra"),
    ("bind_cam_right", "Camera right", "Camera destra"),
    ("bind_pause", "Pause", "Pausa"),
    ("bind_menu", "Menu / Back", "Menu / Indietro"),
    ("gui_news", "What is new in this release", "Cosa c'e di nuovo in questa versione"),
    ("gui_details", "Details", "Dettagli"),
    ("gui_log_file", "Log file", "File di log"),
    (
        "gui_picker_title",
        "Choose the folder of the game",
        "Scegli la cartella del gioco",
    ),
    ("gui_parent", "Parent folder", "Cartella superiore"),
    ("gui_use", "Use this folder", "Usa questa cartella"),
    ("gui_cancel", "Cancel", "Annulla"),
    ("gui_working", "Working...", "Al lavoro..."),
    ("setup_step", "Step", "Fase"),
    ("setup_read", "Reading the copy of the game", "Lettura della copia del gioco"),
    ("setup_translate", "Translating the code of the game", "Traduzione del codice del gioco"),
    ("setup_write", "Writing the translated code", "Salvataggio del codice tradotto"),
    ("setup_build", "Building the translated game", "Compilazione del gioco tradotto"),
    ("setup_rebuild", "Building the translated game again", "Nuova compilazione del gioco tradotto"),
    (
        "setup_note",
        "The first build compiles the translated game and can take several minutes.",
        "La prima compilazione del gioco tradotto richiede diversi minuti.",
    ),
    ("gui_ready", "Ready", "Pronto"),
    (
        "gui_no_copy",
        "No copy of The Settlers 3 in this folder.",
        "Nessuna copia di The Settlers 3 in questa cartella.",
    ),
    (
        "gui_need_build",
        "The game is not translated yet: translate it first.",
        "Il gioco non e ancora tradotto: traducilo prima.",
    ),
    (
        "gui_translating",
        "The copy is translated and built. This takes some minutes.",
        "La copia viene tradotta e compilata. Ci vuole qualche minuto.",
    ),
    (
        "gui_starting",
        "Starting the translated game...",
        "Avvio del gioco tradotto...",
    ),
    (
        "gui_stopped",
        "The translated game stopped ({}).",
        "Il gioco tradotto si e fermato ({}).",
    ),
    ("gui_closed", "The game closed.", "Il gioco si e chiuso."),
    (
        "gui_failed",
        "The work did not finish.",
        "Il lavoro non e finito.",
    ),
    ("gui_data_dir", "Data folder", "Cartella dei dati"),
    (
        "gui_exe",
        "The game program: {}",
        "Il programma del gioco: {}",
    ),
    (
        "gui_need_rust",
        "The Rust toolchain is needed to build the translated game.",
        "Serve la toolchain Rust per compilare il gioco tradotto.",
    ),
    (
        "gui_install_rust",
        "Install the Rust toolchain",
        "Installa la toolchain Rust",
    ),
    (
        "gui_toolchain_ready",
        "The Rust toolchain is installed",
        "La toolchain Rust e installata",
    ),
    (
        "no_rust",
        "Rust is not installed on this machine. Install it from https://rustup.rs, or let the launcher install it.",
        "Rust non e installato su questa macchina. Installalo da https://rustup.rs, o lascia che il launcher lo installi.",
    ),
    (
        "gui_looked",
        "These folders were looked in:",
        "Queste cartelle sono state cercate:",
    ),
    (
        "wrong_copy",
        "This folder has no copy of The Settlers 3 in it. Choose the folder GOG installed the game in.",
        "Questa cartella non ha una copia di The Settlers 3. Scegli la cartella dove GOG ha installato il gioco.",
    ),
    ("already_built", "Already built", "Già compilato"),
    (
        "no_build",
        "There is nothing to build again and no copy of the game. Choose the copy of the game.",
        "Non c'è nulla da ricompilare e nessuna copia del gioco. Scegli la copia del gioco.",
    ),
    ("prepared", "The translated game is ready", "Il gioco tradotto è pronto"),
    (
        "gui_tagline",
        "The recomp, written in Rust",
        "Il recomp, scritto in Rust",
    ),
    ("gui_stop", "Stop the game", "Ferma il gioco"),
    ("gui_back", "Back to the launcher", "Torna al launcher"),
    (
        "gui_waiting",
        "The game is starting...",
        "Il gioco sta partendo...",
    ),
    ("game_guide", "Guide", "Guida"),
];

/// The text for a key in the given language.
pub fn t(language: &str, key: &str) -> &'static str {
    match WORDS.iter().find(|(name, _, _)| *name == key) {
        Some((_, english, italian)) => {
            if language.starts_with("it") {
                italian
            } else {
                english
            }
        }
        None => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_has_two_languages() {
        for (key, english, italian) in WORDS {
            assert!(!english.is_empty(), "{key} has no English");
            assert!(!italian.is_empty(), "{key} has no Italian");
        }
    }

    #[test]
    fn a_missing_key_is_empty() {
        assert_eq!(t("en", "no_such_key"), "");
    }

    #[test]
    fn both_languages_have_the_same_places() {
        for (key, english, italian) in WORDS {
            assert_eq!(
                english.matches("{}").count(),
                italian.matches("{}").count(),
                "{key} has a different number of places in the two languages"
            );
        }
    }
}
