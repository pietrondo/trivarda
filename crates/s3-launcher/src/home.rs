//! The home page of the launcher.
//!
//! The page is a file of its own: the launcher writes it with the data of
//! the player's copy and opens it in the browser.

use std::path::{Path, PathBuf};

use crate::copy::GameCopy;

const TEMPLATE: &str = include_str!("../../../assets/home.html");

pub struct Home {
    pub copy_path: String,
    pub copy_exe: String,
    pub copy_sha: String,
    pub languages: String,
    pub functions: String,
    pub instructions: String,
    pub untranslated: String,
    pub data_dir: String,
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The numbers of the last translation, if there was one.
fn from_report(build: &Path) -> (String, String, String) {
    let report = build.join("report.md");
    let text = match std::fs::read_to_string(report) {
        Ok(text) => text,
        Err(_) => return ("0".into(), "0".into(), "0".into()),
    };
    let mut numbers = ("0".to_string(), "0".to_string(), "0".to_string());
    for line in text.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim().to_string();
        match key.trim() {
            "- functions" => numbers.0 = value,
            "- instructions" => numbers.1 = value,
            "- not translated" => numbers.2 = value,
            _ => {}
        }
    }
    numbers
}

/// Writes the home page and returns where it is.
pub fn write(
    copy: Option<&GameCopy>,
    data_dir: &Path,
    commands: &[String],
) -> Result<PathBuf, String> {
    let (functions, instructions, untranslated) = from_report(&data_dir.join("build"));
    let home = Home {
        copy_path: copy
            .map(|game| game.root.display().to_string())
            .unwrap_or_else(|| "not found".to_string()),
        copy_exe: copy
            .map(|game| game.exe.display().to_string())
            .unwrap_or_else(|| "not found".to_string()),
        copy_sha: copy
            .map(|game| game.sha256.clone())
            .unwrap_or_else(|| "not known".to_string()),
        languages: copy
            .map(|game| game.languages.join(", "))
            .filter(|languages| !languages.is_empty())
            .unwrap_or_else(|| "not known".to_string()),
        functions,
        instructions,
        untranslated,
        data_dir: data_dir.display().to_string(),
    };
    let page = TEMPLATE
        .replace("{{COPY_PATH}}", &escape(&home.copy_path))
        .replace("{{COPY_EXE}}", &escape(&home.copy_exe))
        .replace("{{COPY_SHA}}", &escape(&home.copy_sha))
        .replace("{{LANGUAGES}}", &escape(&home.languages))
        .replace("{{FUNCTIONS}}", &home.functions)
        .replace("{{INSTRUCTIONS}}", &home.instructions)
        .replace("{{UNTRANSLATED}}", &home.untranslated)
        .replace("{{DATA_DIR}}", &escape(&home.data_dir))
        .replace("{{CMD_DETECT}}", &escape(commands.first().map(String::as_str).unwrap_or("")))
        .replace("{{CMD_SETUP}}", &escape(commands.get(1).map(String::as_str).unwrap_or("")))
        .replace("{{CMD_RUN}}", &escape(commands.get(2).map(String::as_str).unwrap_or("")));
    std::fs::create_dir_all(data_dir).map_err(|error| error.to_string())?;
    let path = data_dir.join("home.html");
    std::fs::write(&path, page).map_err(|error| error.to_string())?;
    Ok(path)
}

/// Opens a file in the browser of the player.
pub fn open(path: &Path) -> Result<(), String> {
    let result = if cfg!(windows) {
        std::process::Command::new("cmd")
            .args(["/c", "start", "", &path.display().to_string()])
            .status()
    } else {
        std::process::Command::new("xdg-open")
            .arg(path)
            .status()
    };
    match result {
        // The browser says with its code that it did not open the
        // page: the player must know that the page did not open.
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("the browser did not open the page ({status})")),
        Err(error) => Err(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_has_no_placeholder_left() {
        let dir = std::env::temp_dir().join("s3-home-test");
        let path = write(None, &dir, &["a".into(), "b".into(), "c".into()]).unwrap();
        let page = std::fs::read_to_string(&path).unwrap();
        assert!(!page.contains("{{"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
