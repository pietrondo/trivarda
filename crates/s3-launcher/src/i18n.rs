//! The words of the launcher, in English and Italian.

/// The text for a key in the given language.
pub fn t(language: &str, key: &str) -> &'static str {
    let italian = language.starts_with("it");
    match (key, italian) {
        ("not_found", false) => "No copy of The Settlers 3 was found. Give the game folder as an argument.",
        ("not_found", true) => "Nessuna copia di The Settlers 3 trovata. Passa la cartella del gioco come argomento.",
        ("copy_at", false) => "Copy of the game: {}",
        ("copy_at", true) => "Copia del gioco: {}",
        ("sha", false) => "S3.EXE sha256: {}",
        ("sha", true) => "S3.EXE sha256: {}",
        ("known_build", false) => "This build is the one the recompiler knows.",
        ("known_build", true) => "Questa e la versione che il recompilatore conosce.",
        ("unknown_build", false) => "This build has not been checked yet. The translation may be wrong.",
        ("unknown_build", true) => "Questa versione non e ancora stata controllata. La traduzione potrebbe essere sbagliata.",
        ("size", false) => "Size of the game program: {}",
        ("size", true) => "Dimensione del programma del gioco: {}",
        ("blocks", false) => "Basic blocks: {}",
        ("blocks", true) => "Blocchi di base: {}",
        ("languages", false) => "Languages in this copy: {}",
        ("languages", true) => "Lingue in questa copia: {}",
        ("translated", false) => "Translated: {} functions, {} instructions, {} not translated yet.",
        ("translated", true) => "Tradotto: {} funzioni, {} istruzioni, {} non ancora tradotte.",
        ("built", false) => "The translated game is built: {}",
        ("built", true) => "Il gioco tradotto e compilato: {}",
        ("build_failed", false) => "The build did not finish. A Rust toolchain (cargo) is needed.",
        ("build_failed", true) => "La compilazione non e finita. Serve una toolchain Rust (cargo).",
        ("home", false) => "The home page is written here: {}",
        ("home", true) => "La pagina iniziale e qui: {}",
        ("running", false) => "Starting the translated game.",
        ("running", true) => "Avvio del gioco tradotto.",
        ("data_dir", false) => "Data folder: {}",
        ("data_dir", true) => "Cartella dei dati: {}",
        ("ui_language", false) => "Launcher language: {}",
        ("ui_language", true) => "Lingua del launcher: {}",
        _ => "",
    }
}
