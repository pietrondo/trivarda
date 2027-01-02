//! The settings of the launcher, in a small TOML file.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The name the game knows the language of the launcher by.
pub fn game_language_of(language: &str) -> String {
    if language.starts_with("it") {
        "Italian".to_string()
    } else {
        "English".to_string()
    }
}

pub struct Settings {
    /// The language of the launcher's own words: "en" or "it".
    pub ui_language: String,
    /// The language the game runs in: "auto" or a language name.
    pub game_language: String,
    /// True when the game speaks the language of the launcher: the
    /// player chooses another one for the game in the options.
    pub game_language_follows: bool,
    /// The mode of the screen the game starts with: "auto",
    /// "640x480", "800x600" or "1024x768".
    pub game_resolution: String,
    /// How fast the time of the game goes: 1 to 5.
    pub game_speed: u8,
    /// The folder of the player's copy of the game.
    pub game_folder: String,
    /// "fullscreen" or "windowed".
    pub screen_mode: String,
    /// "fit", "original", or "stretch" (widescreen fill).
    pub screen_scale: String,
    /// "sharp" or "smooth".
    pub screen_filter: String,
    /// Master sound effect volume percentage (`0..=100`).
    pub audio_volume: u8,
    /// Whether sound playback is muted.
    pub audio_muted: bool,
    /// Whether optional XInput gamepad translation is enabled.
    pub gamepad_enabled: bool,
    /// Whether the picture of the game is upscaled on the graphics card
    /// with FSR 1 EASU in the window of the launcher.
    pub bigger_pictures: bool,
    /// Whether the game skips startup intro videos (`Intro = 0`).
    pub skip_intro: bool,
    /// Whether the game uses alternate scroll mode (`ScrollMode = 1`).
    pub alt_scroll_mode: bool,
    /// Camera scroll speed (`ScrollSpeed`, `1..=10`, default `5`).
    pub scroll_speed: u8,
    /// Fog-of-war reveal speed (`FogSpeed`, `1..=5`, default `1`).
    pub fog_speed: u8,
    /// Whether in-game building help overlays are shown (`BuildHelp`).
    pub build_help: bool,
    /// Whether in-game tips and tricks popups are shown (`Tips&Tricks`).
    pub tips_and_tricks: bool,
    /// Remapped host key name -> guest key name.
    pub controls: BTreeMap<String, String>,
}

impl Settings {
    pub fn default() -> Settings {
        Settings {
            ui_language: "en".to_string(),
            game_language: "auto".to_string(),
            game_language_follows: true,
            game_resolution: "auto".to_string(),
            game_speed: 1,
            game_folder: String::new(),
            screen_mode: "fullscreen".to_string(),
            screen_scale: "stretch".into(),
            screen_filter: "sharp".into(),
            audio_volume: 100,
            audio_muted: false,
            gamepad_enabled: false,
            bigger_pictures: false,
            skip_intro: false,
            alt_scroll_mode: false,
            scroll_speed: 5,
            fog_speed: 1,
            build_help: true,
            tips_and_tricks: true,
            controls: BTreeMap::new(),
        }
    }

    /// The language the game speaks: the one of the launcher, unless the
    /// player chose another one for the game in the options.
    ///
    /// A language written by another launcher (or an old settings file)
    /// is an explicit choice even when the follows flag is still on:
    /// only "auto", empty and the English default let the game follow
    /// the launcher.
    pub fn effective_game_language(&self) -> String {
        let followed = game_language_of(&self.ui_language);
        let explicit = self.game_language.trim();
        let automatic = explicit.is_empty()
            || explicit.eq_ignore_ascii_case("auto")
            || explicit.eq_ignore_ascii_case("English")
            || explicit.eq_ignore_ascii_case("en");
        if self.game_language_follows && automatic {
            followed
        } else if explicit.is_empty() || explicit.eq_ignore_ascii_case("auto") {
            followed
        } else {
            explicit.to_string()
        }
    }

    pub fn effective_audio_volume(&self) -> u8 {
        if self.audio_muted {
            0
        } else {
            self.audio_volume.min(100)
        }
    }

    /// Passes all player settings to the guest process environment.
    pub fn apply_guest_env(&self, cmd: &mut std::process::Command, data_dir: &Path) {
        cmd.env("RECOMP_DATA_DIR", data_dir)
            .env("TRIVARDA_GAME_LANGUAGE", self.effective_game_language())
            .env("TRIVARDA_GAME_RESOLUTION", &self.game_resolution)
            .env("TRIVARDA_GAME_SPEED", self.game_speed.to_string())
            .env("RECOMP_AUDIO_VOLUME", self.effective_audio_volume().to_string())
            .env("TRIVARDA_SCROLL_SPEED", self.scroll_speed.clamp(1, 10).to_string())
            .env("TRIVARDA_FOG_SPEED", self.fog_speed.clamp(1, 5).to_string());
        if self.game_resolution.eq_ignore_ascii_case("16:9") {
            cmd.env("TRIVARDA_NATIVE_WIDE", "1");
        }
        if self.skip_intro {
            cmd.env("TRIVARDA_SKIP_INTRO", "1");
        }
        if self.alt_scroll_mode {
            cmd.env("TRIVARDA_SCROLL_MODE", "1");
        }
        if !self.build_help {
            cmd.env("TRIVARDA_NO_BUILD_HELP", "1");
        }
        if !self.tips_and_tricks {
            cmd.env("TRIVARDA_NO_TIPS", "1");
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
                ("game_resolution", &mut settings.game_resolution),
                ("game_folder", &mut settings.game_folder),
                ("screen_mode", &mut settings.screen_mode),
                ("screen_scale", &mut settings.screen_scale),
                ("screen_filter", &mut settings.screen_filter),
            ] {
                if let Some(value) = doc.get(key).and_then(toml_edit::Item::as_str) {
                    *target = value.to_owned();
                }
            }
            if let Some(follows) = doc.get("game_language_follows").and_then(toml_edit::Item::as_bool) {
                settings.game_language_follows = follows;
            }
            if let Some(speed) = doc.get("game_speed").and_then(toml_edit::Item::as_integer) {
                settings.game_speed = speed.clamp(1, 5) as u8;
            }
            if let Some(volume) = doc.get("audio_volume").and_then(toml_edit::Item::as_integer) {
                settings.audio_volume = volume.clamp(0, 100) as u8;
            }
            if let Some(muted) = doc.get("audio_muted").and_then(toml_edit::Item::as_bool) {
                settings.audio_muted = muted;
            }
            if let Some(enabled) = doc.get("gamepad_enabled").and_then(toml_edit::Item::as_bool) {
                settings.gamepad_enabled = enabled;
            }
            if let Some(enabled) = doc.get("bigger_pictures").and_then(toml_edit::Item::as_bool) {
                settings.bigger_pictures = enabled;
            }
            if let Some(enabled) = doc.get("skip_intro").and_then(toml_edit::Item::as_bool) {
                settings.skip_intro = enabled;
            }
            if let Some(enabled) = doc.get("alt_scroll_mode").and_then(toml_edit::Item::as_bool) {
                settings.alt_scroll_mode = enabled;
            }
            if let Some(speed) = doc.get("scroll_speed").and_then(toml_edit::Item::as_integer) {
                settings.scroll_speed = speed.clamp(1, 10) as u8;
            }
            if let Some(speed) = doc.get("fog_speed").and_then(toml_edit::Item::as_integer) {
                settings.fog_speed = speed.clamp(1, 5) as u8;
            }
            if let Some(enabled) = doc.get("build_help").and_then(toml_edit::Item::as_bool) {
                settings.build_help = enabled;
            }
            if let Some(enabled) = doc.get("tips_and_tricks").and_then(toml_edit::Item::as_bool) {
                settings.tips_and_tricks = enabled;
            }
            if let Some(table) = doc.get("controls").and_then(toml_edit::Item::as_table) {
                for (host, guest) in table.iter() {
                    if let Some(value) = guest.as_str() {
                        settings.controls.insert(host.to_owned(), value.to_owned());
                    }
                }
            }
            return settings;
        }
        // Older Windows builds wrote unescaped paths in double quotes.
        let mut in_controls = false;
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                in_controls = line == "[controls]";
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim().trim_matches('"');
            let value = value.trim().trim_matches('"');
            if in_controls {
                settings.controls.insert(key.to_string(), value.to_string());
                continue;
            }
            match key {
                "ui_language" => settings.ui_language = value.to_string(),
                "game_language" => settings.game_language = value.to_string(),
                "game_language_follows" => settings.game_language_follows = value == "true",
                "game_resolution" => settings.game_resolution = value.to_string(),
                "game_speed" => {
                    if let Ok(v) = value.parse::<i64>() {
                        settings.game_speed = v.clamp(1, 5) as u8;
                    }
                }
                "game_folder" => settings.game_folder = value.to_string(),
                "screen_mode" => settings.screen_mode = value.to_string(),
                "screen_scale" => settings.screen_scale = value.to_string(),
                "screen_filter" => settings.screen_filter = value.to_string(),
                "audio_volume" => {
                    if let Ok(v) = value.parse::<i64>() {
                        settings.audio_volume = v.clamp(0, 100) as u8;
                    }
                }
                "audio_muted" => {
                    if let Ok(v) = value.parse::<bool>() {
                        settings.audio_muted = v;
                    }
                }
                "gamepad_enabled" => {
                    if let Ok(v) = value.parse::<bool>() {
                        settings.gamepad_enabled = v;
                    }
                }
                "bigger_pictures" => {
                    if let Ok(v) = value.parse::<bool>() {
                        settings.bigger_pictures = v;
                    }
                }
                "skip_intro" => {
                    if let Ok(v) = value.parse::<bool>() {
                        settings.skip_intro = v;
                    }
                }
                "alt_scroll_mode" => {
                    if let Ok(v) = value.parse::<bool>() {
                        settings.alt_scroll_mode = v;
                    }
                }
                "scroll_speed" => {
                    if let Ok(v) = value.parse::<i64>() {
                        settings.scroll_speed = v.clamp(1, 10) as u8;
                    }
                }
                _ => {}
            }
        }
        settings
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let mut text = format!(
            "# Settings of the launcher for The Settlers 3.\nui_language = {}\ngame_language = {}\ngame_language_follows = {}\ngame_resolution = {}\ngame_speed = {}\ngame_folder = {}\nscreen_mode = {}\nscreen_scale = {}\nscreen_filter = {}\naudio_volume = {}\naudio_muted = {}\ngamepad_enabled = {}\nbigger_pictures = {}\nskip_intro = {}\nalt_scroll_mode = {}\nscroll_speed = {}\nfog_speed = {}\nbuild_help = {}\ntips_and_tricks = {}\n",
            toml_string(&self.ui_language),
            toml_string(&self.game_language),
            self.game_language_follows,
            toml_string(&self.game_resolution),
            self.game_speed.clamp(1, 5),
            toml_string(&self.game_folder),
            toml_string(&self.screen_mode),
            toml_string(&self.screen_scale),
            toml_string(&self.screen_filter),
            self.audio_volume.min(100),
            self.audio_muted,
            self.gamepad_enabled,
            self.bigger_pictures,
            self.skip_intro,
            self.alt_scroll_mode,
            self.scroll_speed.clamp(1, 10),
            self.fog_speed.clamp(1, 5),
            self.build_help,
            self.tips_and_tricks,
        );
        if !self.controls.is_empty() {
            text.push_str("\n[controls]\n");
            for (host, guest) in &self.controls {
                text.push_str(&format!("{} = {}\n", toml_string(host), toml_string(guest)));
            }
        }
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

/// Copies existing `*.sav` files in `{data_dir}/saves` into
/// `{data_dir}/saves/backups` and keeps at most `keep` backups per save name.
pub fn backup_saves(data_dir: &Path, keep: usize) {
    if keep == 0 {
        return;
    }
    let saves = data_dir.join("saves");
    let Ok(entries) = std::fs::read_dir(&saves) else {
        return;
    };
    let backups = saves.join("backups");
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    for entry in entries.flatten() {
        let path = entry.path();
        let is_sav = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("sav"))
            .unwrap_or(false);
        if !is_sav || !path.is_file() {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if std::fs::create_dir_all(&backups).is_err() {
            return;
        }
        let target = backups.join(format!("{stem}.{stamp}.sav"));
        if !target.exists() {
            let _ = std::fs::copy(&path, &target);
        }
        let prefix = format!("{stem}.");
        let mut group: Vec<PathBuf> = std::fs::read_dir(&backups)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with(&prefix) && n.ends_with(".sav"))
                    .unwrap_or(false)
            })
            .collect();
        group.sort();
        while group.len() > keep {
            let oldest = group.remove(0);
            let _ = std::fs::remove_file(oldest);
        }
    }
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
        assert_eq!(Settings::default().screen_scale, "stretch");
        assert_eq!(Settings::default().screen_mode, "fullscreen");
        assert_eq!(Settings::default().effective_audio_volume(), 100);
        let dir = std::env::temp_dir().join("s3-settings-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.toml");
        let mut controls = BTreeMap::new();
        controls.insert("W".to_string(), "ArrowUp".to_string());
        controls.insert("S".to_string(), "ArrowDown".to_string());
        let settings = Settings {
            ui_language: "it".to_string(),
            game_language: "German".to_string(),
            game_language_follows: false,
            game_resolution: "1024x768".to_string(),
            game_speed: 3,
            game_folder: "C:\\Games\\Settlers 3".to_string(),
            screen_mode: "windowed".into(),
            screen_scale: "stretch".into(),
            screen_filter: "smooth".into(),
            audio_volume: 65,
            audio_muted: true,
            gamepad_enabled: true,
            bigger_pictures: true,
            skip_intro: true,
            alt_scroll_mode: true,
            scroll_speed: 8,
            fog_speed: 3,
            build_help: false,
            tips_and_tricks: false,
            controls,
        };
        assert_eq!(settings.effective_audio_volume(), 0);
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
        assert!(!read.game_language_follows);
        // Without the flag, the game follows the language of the launcher.
        let plain = Settings::default();
        assert!(plain.game_language_follows);
        assert_eq!(plain.effective_game_language(), "English");
        assert_eq!(read.game_resolution, "1024x768");
        assert_eq!(read.game_speed, 3);
        assert_eq!(read.screen_mode, "windowed");
        assert_eq!(read.screen_scale, "stretch");
        assert_eq!(read.screen_filter, "smooth");
        assert_eq!(read.game_folder, "C:\\Games\\Settlers 3");
        assert_eq!(read.audio_volume, 65);
        assert!(read.audio_muted);
        assert!(read.gamepad_enabled);
        assert!(read.bigger_pictures);
        assert!(read.skip_intro);
        assert!(read.alt_scroll_mode);
        assert_eq!(read.scroll_speed, 8);
        assert_eq!(read.fog_speed, 3);
        assert!(!read.build_help);
        assert!(!read.tips_and_tricks);
        assert_eq!(read.controls.get("W").map(String::as_str), Some("ArrowUp"));
        assert_eq!(read.controls.get("S").map(String::as_str), Some("ArrowDown"));
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn an_explicit_game_language_is_kept_even_when_the_follows_flag_is_on() {
        let mut settings = Settings::default();
        settings.ui_language = "en".into();
        settings.game_language = "Italian".into();
        settings.game_language_follows = true;
        assert_eq!(settings.effective_game_language(), "Italian");
        settings.ui_language = "it".into();
        settings.game_language = "German".into();
        settings.game_language_follows = true;
        assert_eq!(settings.effective_game_language(), "German");
        settings.ui_language = "it".into();
        settings.game_language = "auto".into();
        assert_eq!(settings.effective_game_language(), "Italian");
        settings.game_language = "English".into();
        settings.game_language_follows = false;
        assert_eq!(settings.effective_game_language(), "English");
    }

    #[test]
    fn legacy_settings_keep_safe_defaults() {
        let dir = std::env::temp_dir().join("s3-settings-legacy-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.toml");
        std::fs::write(
            &path,
            "ui_language = \"it\"\ngame_language = \"en\"\ngame_folder = \"C:\\Games\\S3\"\n",
        )
        .unwrap();
        let read = Settings::load(&path);
        assert_eq!(read.ui_language, "it");
        assert_eq!(read.screen_mode, "fullscreen");
        assert_eq!(read.screen_scale, "stretch");
        assert_eq!(read.screen_filter, "sharp");
        assert_eq!(read.game_resolution, "auto");
        assert_eq!(read.game_speed, 1);
        assert_eq!(read.audio_volume, 100);
        assert!(!read.audio_muted);
        assert!(!read.gamepad_enabled);
        assert!(!read.bigger_pictures);
        assert!(!read.skip_intro);
        assert!(!read.alt_scroll_mode);
        assert_eq!(read.scroll_speed, 5);
        assert_eq!(read.fog_speed, 1);
        assert!(read.build_help);
        assert!(read.tips_and_tricks);
        assert!(read.controls.is_empty());
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn backup_saves_copies_sav_and_prunes_old_backups() {
        let dir = std::env::temp_dir().join(format!("s3-backup-test-{}", std::process::id()));
        let saves = dir.join("saves");
        let backups = saves.join("backups");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&backups).unwrap();
        std::fs::write(saves.join("slot 1.sav"), b"current").unwrap();
        for ts in [1u64, 2, 3, 4, 5] {
            std::fs::write(backups.join(format!("slot 1.{ts}.sav")), b"old").unwrap();
        }
        backup_saves(&dir, 3);
        let kept = std::fs::read_dir(&backups).unwrap().count();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(kept, 3);
    }

    #[test]
    fn the_16_9_choice_turns_on_the_native_wide_layout() {
        let mut settings = Settings::default();
        settings.game_resolution = "16:9".into();
        let mut cmd = std::process::Command::new("echo");
        settings.apply_guest_env(&mut cmd, Path::new("/tmp"));
        assert!(cmd
            .get_envs()
            .any(|(key, value)| key == "TRIVARDA_NATIVE_WIDE"
                && value == Some(std::ffi::OsStr::new("1"))));
        settings.game_resolution = "1024x768".into();
        let mut cmd = std::process::Command::new("echo");
        settings.apply_guest_env(&mut cmd, Path::new("/tmp"));
        assert!(!cmd
            .get_envs()
            .any(|(key, _)| key == "TRIVARDA_NATIVE_WIDE"));
    }
}
