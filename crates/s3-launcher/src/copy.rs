//! Finds and checks the player's copy of the game.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// The copy of the game the player owns.
pub struct GameCopy {
    pub root: PathBuf,
    pub exe: PathBuf,
    pub sha256: String,
    pub bytes: u64,
    /// The languages the copy carries, as GOG names them.
    pub languages: Vec<String>,
}

/// The builds of the game the recompiler knows. The hash is of S3.EXE.
pub const KNOWN_BUILDS: &[(&str, &str)] = &[(
    "00a925cfdcfc3349b5d0f3b8a4c312f01b813e363b4464f6f3d6de17804d950b",
    "The Settlers 3 - Ultimate Collection, GOG 1.60 (patch 1.6), Windows build",
)];

/// Finds a file or a folder by name, ignoring the case. Linux is
/// strict about the case and a copy made elsewhere may not be.
fn find_ignore_case(folder: &Path, name: &str, want_folder: bool) -> Option<PathBuf> {
    let entries = std::fs::read_dir(folder).ok()?;
    for entry in entries.flatten() {
        let entry_name = entry.file_name();
        let entry_name = entry_name.to_string_lossy();
        if entry_name.eq_ignore_ascii_case(name) {
            let path = entry.path();
            let is_folder = path.is_dir();
            if is_folder == want_folder {
                return Some(path);
            }
        }
    }
    None
}

/// The game executable of the copy, whatever the case of its name.
fn game_exe(folder: &Path) -> Option<PathBuf> {
    find_ignore_case(folder, "S3.EXE", false)
}

fn is_game_folder(folder: &Path) -> bool {
    game_exe(folder).is_some() && find_ignore_case(folder, "GFX", true).is_some()
}

/// The drives of the machine.
fn drives() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for letter in 'C'..='Z' {
        let root = PathBuf::from(format!("{letter}:\\"));
        if root.is_dir() {
            out.push(root);
        }
    }
    out
}

/// Where a GOG install of the game may live.
pub fn known_locations() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        let galaxy = Path::new(&appdata).join("../GOG Galaxy/Games");
        out.push(galaxy.join("Settlers 3 Ultimate"));
    }
    if let Ok(home) = std::env::var("HOME") {
        out.push(Path::new(&home).join(".local/share/gog/Games/Settlers 3 Ultimate"));
        out.push(Path::new(&home).join("GOG Games/Settlers 3 Ultimate"));
        out.push(Path::new(&home).join(".steam/steam/steamapps/common/Settlers 3"));
    }
    // GOG and Steam on every drive of the machine: GOG installs the game
    // wherever the player made it, and that is often the root of a drive.
    for root in drives() {
        for name in ["Settlers 3 Ultimate", "The Settlers 3"] {
            out.push(root.join("GOG Galaxy/Games").join(name));
        }
        for library in [
            "SteamLibrary/steamapps/common",
            "Steam/steamapps/common",
            "Games/SteamLibrary/steamapps/common",
        ] {
            for name in ["The Settlers 3", "Settlers 3"] {
                out.push(root.join(library).join(name));
            }
        }
    }
    out.push(PathBuf::from("/opt/gog/Games/Settlers 3 Ultimate"));
    out.push(PathBuf::from("/usr/share/gog/Games/Settlers 3 Ultimate"));
    out
}

/// Finds the game: the folder the player names, or a GOG install.
pub fn locate(folder: Option<&Path>) -> Result<GameCopy, String> {
    let root = match folder {
        Some(path) => {
            if !is_game_folder(path) {
                return Err(format!(
                    "{} does not hold The Settlers 3: S3.EXE and GFX are missing",
                    path.display()
                ));
            }
            path.to_path_buf()
        }
        None => known_locations()
            .into_iter()
            .find(|path| is_game_folder(path))
            .ok_or("no copy of The Settlers 3 was found. Give the game folder as an argument.")?,
    };
    let exe = game_exe(&root).ok_or("the copy has no S3.EXE")?;
    let data = std::fs::read(&exe).map_err(|error| format!("cannot read {}: {error}", exe.display()))?;
    let sha256 = hash(&data);
    Ok(GameCopy {
        languages: languages_of(&root),
        root,
        exe,
        sha256,
        bytes: data.len() as u64,
    })
}

pub fn hash(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    format!("{:x}", hasher.finalize())
}

/// The languages of the copy, read from the GOG information file.
pub fn languages_of(root: &Path) -> Vec<String> {
    let mut languages = Vec::new();
    let entries = match std::fs::read_dir(root) {
        Ok(entries) => entries,
        Err(_) => return languages,
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with("goggame-") || !name.ends_with(".info") {
            continue;
        }
        let text = match std::fs::read_to_string(entry.path()) {
            Ok(text) => text,
            Err(_) => continue,
        };
        if let Some(list) = text.split("\"languages\"").nth(1) {
            if let Some(array) = list.split('[').nth(1) {
                if let Some(array) = array.split(']').next() {
                    for value in array.split(',') {
                        let code = value.trim().trim_matches('"');
                        if !code.is_empty() {
                            languages.push(language_name(code).to_string());
                        }
                    }
                }
            }
        }
    }
    languages.sort();
    languages.dedup();
    languages
}

/// The name GOG gives a language code.
pub fn language_name(code: &str) -> &str {
    match code {
        "en-US" | "en" => "English",
        "de" | "de-DE" => "German",
        "pl" | "pl-PL" => "Polish",
        "fr" | "fr-FR" => "French",
        "it" | "it-IT" => "Italian",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_are_sha256() {
        assert_eq!(
            hash(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn language_codes_are_named() {
        assert_eq!(language_name("en-US"), "English");
        assert_eq!(language_name("pl"), "Polish");
    }

    #[test]
    fn the_executable_is_found_whatever_the_case() {
        let dir = std::env::temp_dir().join("s3-case-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("gfx")).unwrap();
        std::fs::write(dir.join("s3.exe"), b"MZ").unwrap();
        let exe = game_exe(&dir).unwrap();
        assert!(exe.ends_with("s3.exe"));
        assert!(is_game_folder(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
