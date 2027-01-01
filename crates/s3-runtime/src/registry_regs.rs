//! Reads the installed single-player number from the regs.cmd of a GOG copy.

use std::path::Path;

/// The value of SingleNumber in a GOG regs.cmd, when it is written there.
pub(super) fn single_number_regs_cmd(text: &str) -> Option<String> {
    for line in text.lines() {
        let lower = line.to_ascii_lowercase();
        if !lower.contains("reg add") || !lower.contains("singlenumber") {
            continue;
        }
        if !lower.contains("reg_sz") {
            continue;
        }
        let Some(at) = lower.find("/d").map(|at| at + 2) else {
            continue;
        };
        let rest = line.get(at..)?.trim_start();
        let value = if let Some(quoted) = rest.strip_prefix('"') {
            quoted.split('"').next()?
        } else {
            rest.split_whitespace().next()?
        };
        if !value.is_empty() {
            return Some(value.to_string());
        }
    }
    None
}

/// Reads SingleNumber from the regs.cmd next to the game executable.
pub(super) fn single_number_from_copy(game_exe: &Path) -> Option<String> {
    let dir = game_exe.parent()?;
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        if entry
            .file_name()
            .to_string_lossy()
            .eq_ignore_ascii_case("regs.cmd")
        {
            let text = std::fs::read_to_string(entry.path()).ok()?;
            return single_number_regs_cmd(&text);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_serial_of_the_gog_script_is_read_without_a_hardcoded_value() {
        let text = "REG ADD %regpath% /v \"SingleNumber\" /t REG_SZ /d \"0000-TEST-0000\" /f /reg:32\r\n";
        assert_eq!(single_number_regs_cmd(text).as_deref(), Some("0000-TEST-0000"));
        assert_eq!(single_number_regs_cmd("REG ADD %regpath% /v \"Other\" /d x"), None);
    }

    #[test]
    fn the_script_is_found_whatever_the_case_of_its_name() {
        let dir = std::env::temp_dir().join(format!("s3-regs-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("REGS.CMD"),
            "REG ADD %regpath% /v \"SingleNumber\" /t REG_SZ /d \"1111\" /f /reg:32\n",
        )
        .unwrap();
        let exe = dir.join("S3.EXE");
        assert_eq!(single_number_from_copy(&exe).as_deref(), Some("1111"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
