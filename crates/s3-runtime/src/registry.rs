//! The registry of the guest: the settings the game keeps there.
//!
//! The game of 1999 keeps its options in the registry of Windows, under
//! the key of Blue Byte. Here the registry is a table of values, with
//! the settings the game expects to find. The names of the keys and of
//! the values do not care about the case, as in Windows.

use std::collections::{BTreeMap, BTreeSet};

#[path = "registry_regs.rs"]
mod registry_regs;

/// The kinds of value the registry holds.
pub const REG_SZ: u32 = 1;
pub const REG_BINARY: u32 = 3;
pub const REG_DWORD: u32 = 4;

/// The answers of Windows the game reads.
pub const ERROR_SUCCESS: u32 = 0;
pub const ERROR_FILE_NOT_FOUND: u32 = 2;
pub const ERROR_MORE_DATA: u32 = 234;
pub const ERROR_NO_MORE_ITEMS: u32 = 259;

/// The keys of Windows the game can start from.
const ROOTS: &[(u32, &str)] = &[
    (0x8000_0000, "HKEY_CLASSES_ROOT"),
    (0x8000_0001, "HKEY_CURRENT_USER"),
    (0x8000_0002, "HKEY_LOCAL_MACHINE"),
    (0x8000_0003, "HKEY_USERS"),
    (0x8000_0005, "HKEY_CURRENT_CONFIG"),
];

/// The key of the game, with the settings it reads.
const GAME_KEY: &str = "HKEY_LOCAL_MACHINE\\Software\\BlueByte\\Siedler3\\1.0";

/// The mode of the screen the game starts with.
///
/// The game knows three modes: 640x480, 800x600 and 1024x768, and reads
/// the number of the one it wants in the value Resolution of the registry.
/// The launcher can ask for one of them with the variable
/// TRIVARDA_GAME_RESOLUTION; zero leaves the choice to the game, which
/// starts with the mode of 800x600.
///
/// The numbers are the ones the game counts with, measured on it: one
/// gives the mode of 800x600, two the mode of 1024x768 (the widest the
/// game has, with its own pictures) and three the mode of 640x480.
///
/// The mode of 16:9 is not one the game knows: it takes the widest mode
/// the game has (1024x768), and the launcher stretches the picture to
/// fill the screen.
pub fn resolution_setting() -> u32 {
    resolution_number(&std::env::var("TRIVARDA_GAME_RESOLUTION").unwrap_or_default())
}

/// The number the game counts the modes with.
pub fn resolution_number(mode: &str) -> u32 {
    match mode.trim().to_lowercase().as_str() {
        "640x480" => 3,
        "800x600" => 1,
        "1024x768" | "16:9" | "1280x720" => 2,
        _ => 0,
    }
}


/// Fog-of-war reveal speed (`FogSpeed`, `1..=5`).
///
/// Controlled by `TRIVARDA_FOG_SPEED`; defaults to `1` (original default).
pub fn fog_speed_setting() -> u32 {
    std::env::var("TRIVARDA_FOG_SPEED")
        .ok()
        .and_then(|v| v.trim().parse::<u32>().ok())
        .map(|v| v.clamp(1, 5))
        .unwrap_or(1)
}

/// Whether in-game building help overlays are enabled (`BuildHelp`).
///
/// Controlled by `TRIVARDA_NO_BUILD_HELP=1`; defaults to `1` (enabled).
pub fn build_help_setting() -> u32 {
    u32::from(!crate::env_flag("TRIVARDA_NO_BUILD_HELP"))
}

/// Whether in-game tips and tricks popups are enabled (`Tips&Tricks`).
///
/// Controlled by `TRIVARDA_NO_TIPS=1`; defaults to `1` (enabled).
pub fn tips_setting() -> u32 {
    u32::from(!crate::env_flag("TRIVARDA_NO_TIPS"))
}

/// Camera scroll speed (`ScrollSpeed`, `1..=10`).
///
/// Controlled by `TRIVARDA_SCROLL_SPEED`; defaults to `5` (original default).
pub fn scroll_speed_setting() -> u32 {
    std::env::var("TRIVARDA_SCROLL_SPEED")
        .ok()
        .and_then(|v| v.trim().parse::<u32>().ok())
        .map(|v| v.clamp(1, 10))
        .unwrap_or(5)
}

/// Whether the game uses the alternate scroll mode (`ScrollMode = 1`).
///
/// Controlled by `TRIVARDA_SCROLL_MODE=1`; defaults to `0` (original mode).
pub fn scroll_mode_setting() -> u32 {
    u32::from(crate::env_flag("TRIVARDA_SCROLL_MODE"))
}

/// Whether the game skips the startup intro videos.
///
/// Controlled by `TRIVARDA_SKIP_INTRO=1`; defaults to `1` (original intro).
pub fn intro_setting() -> u32 {
    u32::from(!crate::env_flag("TRIVARDA_SKIP_INTRO"))
}

/// The number the game knows a language by.
///
/// The game keeps the texts of every language in the same file of the
/// pictures (GFX\\Siedler3_09.dat) and picks the block of the one the
/// registry names. The numbers are the ones of Windows: seven is German,
/// nine English, ten Spanish, twelve French, sixteen Italian and
/// thirty-one Polish.
pub fn language_id(language: &str) -> u32 {
    match language_code(language) {
        "de" => 7,
        "es" => 10,
        "fr" => 12,
        "it" => 16,
        "pl" => 31,
        _ => 9,
    }
}

/// The block of the texts of a language, in the files of GFX.
///
/// The files keep the texts of every language in one table: the blocks
/// follow each other, in the order German, English, Italian, French,
/// Polish, Spanish, Korean.
pub fn language_block(language: &str) -> usize {
    match language_code(language) {
        "de" => 0,
        "es" => 5,
        "fr" => 3,
        "it" => 2,
        "pl" => 4,
        _ => 1,
    }
}

/// The code of a language, as the launcher and the runtime name it.
///
/// The player chooses the language by its name ("Italian"), the runtime
/// counts with the code ("it"): every place that asks the language of the
/// game goes through here, so that the choice of the player is the same
/// everywhere.
pub fn language_code(language: &str) -> &'static str {
    match language.trim().to_lowercase().as_str() {
        "de" | "german" | "tedesco" => "de",
        "es" | "spanish" | "spagnolo" => "es",
        "fr" | "french" | "francese" => "fr",
        "it" | "italian" | "italiano" => "it",
        "pl" | "polish" | "polacco" => "pl",
        _ => "en",
    }
}

/// A value of the registry.
#[derive(Clone)]
pub struct Value {
    pub kind: u32,
    pub data: Vec<u8>,
}

impl Value {
    /// A text. The zero that ends it is part of the value, as in Windows.
    pub fn text(text: &str) -> Value {
        let mut data = text.as_bytes().to_vec();
        data.push(0);
        Value {
            kind: REG_SZ,
            data,
        }
    }

    pub fn number(value: u32) -> Value {
        Value {
            kind: REG_DWORD,
            data: value.to_le_bytes().to_vec(),
        }
    }

    pub fn binary(data: Vec<u8>) -> Value {
        Value {
            kind: REG_BINARY,
            data,
        }
    }

    /// The text of the value, without the zero that ends it.
    pub fn as_text(&self) -> String {
        let text = String::from_utf8_lossy(&self.data);
        text.trim_end_matches('\0').to_string()
    }
}

/// The registry of the guest.
pub struct Registry {
    /// The keys that exist, by their whole path in lower case.
    keys: BTreeSet<String>,
    /// The values of every key, by the path of the key and the name.
    values: BTreeMap<String, BTreeMap<String, Value>>,
    /// The keys that are open, by the handle the game uses.
    open: BTreeMap<u32, String>,
    /// The next handle to give.
    next: u32,
}

impl Registry {
    /// A registry with the settings the game expects.
    pub fn new() -> Registry {
        Registry::with_language(crate::game_language())
    }

    /// A registry for a game that speaks a language.
    pub fn with_language(language: &str) -> Registry {
        let mut registry = Registry {
            keys: BTreeSet::new(),
            values: BTreeMap::new(),
            open: BTreeMap::new(),
            next: 0x0001_0000,
        };
        let game = GAME_KEY.to_lowercase();
        let general = format!("{game}\\general");
        let patches = format!("{game}\\patches");
        let index = format!("{game}\\index server");
        registry.make(&general);
        registry.make(&patches);
        registry.make(&index);
        for (name, value) in [
            ("Playername", Value::text("Player")),
            ("SingleNumber", Value::text("")),
            ("SerialNumber", Value::text("")),
            ("Font", Value::text("MS Sans Serif")),
            ("Resolution", Value::number(resolution_setting())),
            ("NoAlpha", Value::number(0)),
            ("NoFlip", Value::number(0)),
            ("FogSpeed", Value::number(fog_speed_setting())),
            ("GDIMouse", Value::number(1)),
            ("SystemBackBuffer", Value::number(0)),
            ("WaitVBlank", Value::number(1)),
            ("ScrollMode", Value::number(scroll_mode_setting())),
            ("ScrollSpeed", Value::number(scroll_speed_setting())),
            ("SoundFormat", Value::number(1)),
            ("CDAudio", Value::number(2)),
            ("VideoFormat", Value::number(1)),
            ("MessageLevel", Value::number(9)),
            ("Intro", Value::number(intro_setting())),
            ("Language", Value::number(language_id(language))),
            ("Tips&Tricks", Value::number(tips_setting())),
            ("Plus", Value::number(1)),
            ("ClanFlag", Value::number(0)),
            ("Mission", Value::number(1)),
            ("FontSize", Value::number(15)),
            ("Newbie", Value::number(0)),
            ("Gold", Value::number(1)),
            ("BuildHelp", Value::number(build_help_setting())),
            ("GameZoneSelection", Value::number(511)),
            ("FirstLogon", Value::number(1)),
            ("BannerId", Value::number(0)),
            ("BannerSubId", Value::number(0)),
            ("Campaigns", Value::binary(Vec::new())),
            ("CampaignsPlus", Value::binary(Vec::new())),
        ] {
            registry.set_value_at(&general, name, value);
        }
        registry.set_value_at(&patches, "convert", Value::text("0"));
        // The game asks the key of the patches whether it is in a
        // patched folder: the value has to be there, its text does not
        // matter.
        registry.set_value_at(&patches, "inpatch", Value::text("0"));
        // The game asks the registry whether DirectDraw is there: the
        // class of it is under HKEY_CLASSES_ROOT, with the file of the
        // library in the default value of the key.
        let library = "C:\\Windows\\SYSTEM\\ddraw.dll";
        for name in [
            "clsid\\{0e9f8400-d9a5-11cf-8f4d00804880b189}",
            "clsid\\{0e9f8400-d9a5-11cf-8f4d-00804880b189}",
            "clsid\\{d7b70ee0-4340-11cf-b063-0020afc2cd35}",
        ] {
            let class = format!("hkey_classes_root\\{name}");
            registry.set_value_at(&class, "", Value::text(library));
            registry.set_value_at(&class, "inprocserver32", Value::text(library));
            registry.set_value_at(&format!("{class}\\inprocserver32"), "", Value::text(library));
        }
        // The game asks the class of DirectDraw for the seed of the
        // network: the value has to be there, its number does not
        // matter.
        registry.set_value_at(
            "hkey_classes_root\\clsid\\{0e9f8400-d9a5-11cf-8f4d00804880b189}",
            "seed",
            Value::number(0),
        );
        registry
    }

    /// Carries over the single-player setting from an installed copy.
    /// On Windows it reads the registry; elsewhere it reads the regs.cmd
    /// that GOG puts next to the game. Nothing is written outside the guest.
    pub fn load_installed_single_player_setting(&mut self, game_exe: &std::path::Path) {
        #[cfg(windows)]
        if let Some(value) = installed_single_player_setting() {
            let general = format!("{GAME_KEY}\\General").to_ascii_lowercase();
            self.set_value_at(&general, "SingleNumber", value);
            return;
        }
        if let Some(value) = registry_regs::single_number_from_copy(game_exe) {
            let general = format!("{GAME_KEY}\\General").to_ascii_lowercase();
            self.set_value_at(&general, "SingleNumber", Value::text(&value));
        }
    }

    /// The whole path of the key a handle stands for.
    fn path(&self, handle: u32) -> Option<String> {
        if let Some((_, name)) = ROOTS.iter().find(|(known, _)| *known == handle) {
            return Some(name.to_lowercase());
        }
        self.open.get(&handle).cloned()
    }

    /// Joins a subkey to the key a handle stands for.
    fn join(&self, handle: u32, subkey: &str) -> Option<String> {
        let base = self.path(handle)?;
        let mut out = base;
        for part in subkey.split('\\') {
            if part.is_empty() {
                continue;
            }
            out.push('\\');
            out.push_str(&part.to_lowercase());
        }
        Some(out)
    }

    /// Makes a key and the keys under it exist.
    fn make(&mut self, path: &str) {
        if let Some(index) = path.rfind('\\') {
            let parent = path[..index].to_string();
            self.make(&parent);
        }
        self.keys.insert(path.to_string());
        self.values.entry(path.to_string()).or_default();
    }

    /// Writes a value of a key, by the path of the key.
    fn set_value_at(&mut self, path: &str, name: &str, value: Value) {
        self.make(path);
        self.values
            .get_mut(path)
            .expect("the key is there")
            .insert(name.to_lowercase(), value);
    }

    /// Gives a handle to a key that is open.
    fn new_handle(&mut self, path: String) -> u32 {
        let handle = self.next;
        self.next += 4;
        self.open.insert(handle, path);
        handle
    }

    /// Opens a key that exists.
    pub fn open(&mut self, handle: u32, subkey: &str) -> Result<u32, u32> {
        let path = self.join(handle, subkey).ok_or(ERROR_FILE_NOT_FOUND)?;
        if !self.keys.contains(&path) {
            return Err(ERROR_FILE_NOT_FOUND);
        }
        Ok(self.new_handle(path))
    }

    /// Opens a key, making it if it is not there.
    /// It says if the key was already there.
    pub fn create(&mut self, handle: u32, subkey: &str) -> Result<(u32, bool), u32> {
        let path = self.join(handle, subkey).ok_or(ERROR_FILE_NOT_FOUND)?;
        let existed = self.keys.contains(&path);
        self.make(&path);
        Ok((self.new_handle(path), existed))
    }

    /// Reads a value of a key.
    pub fn query(&self, handle: u32, name: &str) -> Option<&Value> {
        let path = self.path(handle)?;
        self.values.get(&path)?.get(&name.to_lowercase())
    }

    /// Writes a value of a key.
    pub fn set_value(&mut self, handle: u32, name: &str, value: Value) -> bool {
        let Some(path) = self.path(handle) else {
            return false;
        };
        self.set_value_at(&path, name, value);
        true
    }

    /// The names of the subkeys of a key.
    pub fn subkeys(&self, handle: u32) -> Vec<String> {
        let Some(path) = self.path(handle) else {
            return Vec::new();
        };
        let prefix = format!("{path}\\");
        let mut names: Vec<String> = self
            .keys
            .iter()
            .filter_map(|key| key.strip_prefix(&prefix))
            .filter(|rest| !rest.contains('\\'))
            .map(|rest| rest.to_string())
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// The values of a key, by name.
    pub fn value_list(&self, handle: u32) -> Vec<(String, Value)> {
        let Some(path) = self.path(handle) else {
            return Vec::new();
        };
        self.values
            .get(&path)
            .map(|values| values.iter().map(|(name, value)| (name.clone(), value.clone())).collect())
            .unwrap_or_default()
    }

    /// Closes a key.
    pub fn close(&mut self, handle: u32) {
        self.open.remove(&handle);
    }

    /// Deletes a key and the keys under it.
    pub fn delete(&mut self, handle: u32, subkey: &str) -> bool {
        let Some(path) = self.join(handle, subkey) else {
            return false;
        };
        let prefix = format!("{path}\\");
        self.keys.retain(|key| key != &path && !key.starts_with(&prefix));
        self.values.retain(|key, _| key != &path && !key.starts_with(&prefix));
        true
    }
}

// The original game is 32-bit even when the translated runtime is 64-bit.
#[cfg(windows)]
fn installed_single_player_setting() -> Option<Value> {
    use std::ffi::c_void;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueA(
            key: isize,
            subkey: *const u8,
            name: *const u8,
            flags: u32,
            kind: *mut u32,
            data: *mut c_void,
            size: *mut u32,
        ) -> i32;
    }

    const HKLM: isize = -2_147_483_646;
    const RRF_RT_REG_SZ: u32 = 0x0000_0002;
    const RRF_SUBKEY_WOW6432KEY: u32 = 0x0002_0000;
    let mut buffer = [0u8; 256];
    let mut size = buffer.len() as u32;
    // SAFETY: NUL-terminated static names, plus a writable buffer and byte count.
    let status = unsafe {
        RegGetValueA(
            HKLM,
            b"Software\\BlueByte\\Siedler3\\1.0\\General\0".as_ptr(),
            b"SingleNumber\0".as_ptr(),
            RRF_RT_REG_SZ | RRF_SUBKEY_WOW6432KEY,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != 0 {
        return None;
    }
    let bytes = buffer.get(..size as usize)?;
    if bytes.len() < 2 || bytes[0] == 0 || !bytes.ends_with(&[0]) {
        return None;
    }
    Some(Value { kind: REG_SZ, data: bytes.to_vec() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_finds_its_settings() {
        let mut registry = Registry::new();
        let handle = registry
            .open(0x8000_0002, "Software\\BlueByte\\Siedler3\\1.0")
            .unwrap();
        assert_eq!(
            registry.subkeys(handle),
            vec!["general", "index server", "patches"]
        );
        let general = registry.open(handle, "General").unwrap();
        assert_eq!(registry.query(general, "Playername").unwrap().as_text(), "Player");
        // The values the game asks for and that were not there: the
        // error of the last one stopped the game.
        assert!(registry.query(general, "SystemBackBuffer").is_some());
        assert_eq!(registry.query(general, "Language").unwrap().kind, REG_DWORD);
    }

    #[test]
    fn the_registry_speaks_the_language_of_the_setting() {
        // The game knows a language by a number: nine is English, the
        // language of the copy of GOG, sixteen is Italian.
        assert_eq!(language_id("en"), 9);
        assert_eq!(language_id("it"), 16);
        assert_eq!(language_id(""), 9);
        // The other languages of the copy of GOG.
        assert_eq!(language_id("German"), 7);
        assert_eq!(language_id("Spanish"), 10);
        assert_eq!(language_id("French"), 12);
        assert_eq!(language_id("Polish"), 31);
        // The name the player chooses and the code the runtime counts
        // with are the same language.
        assert_eq!(language_code("Italian"), "it");
        assert_eq!(language_code("italiano"), "it");
        assert_eq!(language_code("it"), "it");
        assert_eq!(language_code("German"), "de");
        assert_eq!(language_code("auto"), "en");
        assert_eq!(language_code(""), "en");
        // The modes of the screen: the numbers the game counts with.
        assert_eq!(resolution_number("640x480"), 3);
        assert_eq!(resolution_number("800x600"), 1);
        assert_eq!(resolution_number("1024x768"), 2);
        assert_eq!(resolution_number(""), 0);
        // The mode of 16:9 is not one the game knows: it gets the widest
        // mode it has, and the launcher stretches the picture.
        assert_eq!(resolution_number("16:9"), 2);
        assert_eq!(resolution_number("1280x720"), 2);
        for (language, id) in [("en", 9u32), ("it", 16)] {
            let mut registry = Registry::with_language(language);
            let handle = registry
                .open(0x8000_0002, "Software\\BlueByte\\Siedler3\\1.0")
                .unwrap();
            let general = registry.open(handle, "General").unwrap();
            let value = registry.query(general, "Language").unwrap();
            assert_eq!(value.kind, REG_DWORD);
            assert_eq!(value.data, id.to_le_bytes());
        }
    }

    #[test]
    fn the_blocks_of_the_texts_are_the_ones_of_the_languages() {
        // The files of GFX keep the texts of every language in one
        // table: the blocks follow each other, in the order German,
        // English, Italian, French, Polish, Spanish, Korean.
        assert_eq!(language_block("de"), 0);
        assert_eq!(language_block("en"), 1);
        assert_eq!(language_block("it"), 2);
        assert_eq!(language_block("fr"), 3);
        assert_eq!(language_block("pl"), 4);
        assert_eq!(language_block("es"), 5);
        // Without a language of the player, the game speaks English.
        assert_eq!(language_block(""), 1);
        assert_eq!(language_block("auto"), 1);
    }

    #[test]
    fn the_names_do_not_care_about_the_case() {
        let mut registry = Registry::new();
        assert!(registry
            .open(0x8000_0002, "software\\BLUEbyte\\siedler3\\1.0")
            .is_ok());
    }

    #[test]
    fn a_key_that_is_not_there_is_not_found() {
        let mut registry = Registry::new();
        assert_eq!(
            registry.open(0x8000_0002, "Software\\Nothing"),
            Err(ERROR_FILE_NOT_FOUND)
        );
    }

    #[test]
    fn the_values_the_game_writes_come_back() {
        let mut registry = Registry::new();
        let handle = registry
            .open(0x8000_0002, "Software\\BlueByte\\Siedler3\\1.0")
            .unwrap();
        let general = registry.open(handle, "General").unwrap();
        registry.set_value(general, "Playername", Value::text("Pietro"));
        assert_eq!(registry.query(general, "Playername").unwrap().as_text(), "Pietro");
    }

    #[test]
    fn intro_setting_defaults_to_original_and_skips_when_enabled() {
        std::env::remove_var("TRIVARDA_SKIP_INTRO");
        assert_eq!(intro_setting(), 1);
        std::env::set_var("TRIVARDA_SKIP_INTRO", "1");
        assert_eq!(intro_setting(), 0);
        std::env::remove_var("TRIVARDA_SKIP_INTRO");
    }

    #[test]
    fn fog_build_help_and_tips_follow_env_flags() {
        std::env::remove_var("TRIVARDA_FOG_SPEED");
        std::env::remove_var("TRIVARDA_NO_BUILD_HELP");
        std::env::remove_var("TRIVARDA_NO_TIPS");
        assert_eq!(fog_speed_setting(), 1);
        assert_eq!(build_help_setting(), 1);
        assert_eq!(tips_setting(), 1);
        std::env::set_var("TRIVARDA_FOG_SPEED", "9");
        std::env::set_var("TRIVARDA_NO_BUILD_HELP", "1");
        std::env::set_var("TRIVARDA_NO_TIPS", "1");
        assert_eq!(fog_speed_setting(), 5);
        assert_eq!(build_help_setting(), 0);
        assert_eq!(tips_setting(), 0);
        std::env::remove_var("TRIVARDA_FOG_SPEED");
        std::env::remove_var("TRIVARDA_NO_BUILD_HELP");
        std::env::remove_var("TRIVARDA_NO_TIPS");
    }

    #[test]
    fn scroll_speed_setting_clamps_and_defaults_to_five() {
        std::env::remove_var("TRIVARDA_SCROLL_SPEED");
        assert_eq!(scroll_speed_setting(), 5);
        std::env::set_var("TRIVARDA_SCROLL_SPEED", "99");
        assert_eq!(scroll_speed_setting(), 10);
        std::env::set_var("TRIVARDA_SCROLL_SPEED", "0");
        assert_eq!(scroll_speed_setting(), 1);
        std::env::remove_var("TRIVARDA_SCROLL_SPEED");
    }

    #[test]
    fn scroll_mode_setting_defaults_to_original_and_switches_when_enabled() {
        std::env::remove_var("TRIVARDA_SCROLL_MODE");
        assert_eq!(scroll_mode_setting(), 0);
        std::env::set_var("TRIVARDA_SCROLL_MODE", "1");
        assert_eq!(scroll_mode_setting(), 1);
        std::env::remove_var("TRIVARDA_SCROLL_MODE");
    }
}
