//! The settings of the launcher, in a small TOML file.

use std::path::{Path, PathBuf};

pub struct Settings {
    /// The language of the launcher's own words: "en" or "it".
    pub ui_language: String,
    /// The language the game runs in: "auto" or a language name.
    pub game_language: String,
    /// The folder of the player's copy of the game.
    pub game_folder: String,
    pub screen_scale: String,
    pub screen_filter: String,
}

impl Settings {
    pub fn default() -> Settings {
        Settings {
            ui_language: "en".to_string(),
            game_language: "en".to_string(),
            game_folder: String::new(),
            screen_scale: "fit".into(),
            screen_filter: "sharp".into(),
        }
    }

    pub fn load(path: &Path) -> Settings {
        let mut settings = Settings::default();
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(_) => return settings,
        };
        if let Ok(doc) = toml_edit::Document::parse(text.as_str()) {
            for (key, target) in [
                ("ui_language", &mut settings.ui_language),
                ("game_language", &mut settings.game_language),
                ("game_folder", &mut settings.game_folder),
                ("screen_scale", &mut settings.screen_scale),
                ("screen_filter", &mut settings.screen_filter),
            ] {
                if let Some(value) = doc.get(key).and_then(toml_edit::Item::as_str) {
                    *target = value.to_owned();
                }
            }
            return settings;
        }
        // Older Windows builds wrote unescaped paths in double quotes.
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim().trim_matches('"');
            match key.trim() {
                "ui_language" => settings.ui_language = value.to_string(),
                "game_language" => settings.game_language = value.to_string(),
                "game_folder" => settings.game_folder = value.to_string(),
                "screen_scale" => settings.screen_scale = value.to_string(),
                "screen_filter" => settings.screen_filter = value.to_string(),
                _ => {}
            }
        }
        settings
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let text = format!(
            "# Settings of the launcher for The Settlers 3.\nui_language = {}\ngame_language = {}\ngame_folder = {}\nscreen_scale = {}\nscreen_filter = {}\n",
            toml_string(&self.ui_language),
            toml_string(&self.game_language),
            toml_string(&self.game_folder),
            toml_string(&self.screen_scale),
            toml_string(&self.screen_filter),
        );
        std::fs::write(path, text).map_err(|error| error.to_string())
    }
}

/// Quotes one TOML basic string, including Windows path separators.
fn toml_string(value: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => write!(&mut out, "\\u{:04X}", c as u32).unwrap(),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Where the launcher keeps its settings, the translated game and the logs.
///
/// One place for everything. The RecompLauncher gives us its own folder and
/// we use it, so everything stays with the game.
pub fn data_dir() -> PathBuf {
    if let Ok(data) = std::env::var("RECOMPLAUNCHER_DATA") {
        if !data.trim().is_empty() {
            return PathBuf::from(data);
        }
    }
    if cfg!(windows) {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return Path::new(&appdata).join("the-settlers-3-recomp");
        }
    }
    if cfg!(target_os = "macos") {
        if let Ok(home) = std::env::var("HOME") {
            return Path::new(&home).join("Library/Application Support/the-settlers-3-recomp");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return Path::new(&home).join(".local/share/the-settlers-3-recomp");
    }
    PathBuf::from(".")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip() {
        assert_eq!(Settings::default().screen_scale, "fit");
        let dir = std::env::temp_dir().join("s3-settings-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.toml");
        let settings = Settings {
            ui_language: "it".to_string(),
            game_language: "German".to_string(),
            game_folder: "C:\\Games\\Settlers 3".to_string(),
            screen_scale: "fit".into(),
            screen_filter: "smooth".into(),
        };
        settings.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let parsed = toml_edit::Document::parse(text.as_str()).unwrap();
        assert_eq!(
            parsed["game_folder"].as_str(),
            Some(settings.game_folder.as_str())
        );
        let read = Settings::load(&path);
        assert_eq!(read.ui_language, "it");
        assert_eq!(read.game_language, "German");
        assert_eq!(read.screen_scale, "fit");
        assert_eq!(read.screen_filter, "smooth");
        assert_eq!(read.game_folder, "C:\\Games\\Settlers 3");
        std::fs::remove_file(&path).unwrap();
    }
}
