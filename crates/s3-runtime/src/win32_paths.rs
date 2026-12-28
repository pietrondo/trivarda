//! The paths of the game: the folder of the copy and the files in it.

use super::*;


/// The first handle of a folder the game is looking at.
pub(super) const FIND_BASE: u32 = 0x0000_1000;

/// The path of a file of the game, as Windows writes it.
///
/// The long path of Windows starts with a prefix of four letters that
/// the runtime does not need.
pub(super) fn guest_path(cpu: &Cpu, pointer: u32) -> String {
    let path = cpu.mem.read_cstr(pointer, 512);
    path.strip_prefix("\\\\?\\").unwrap_or(&path).to_string()
}

/// The path of the program, in the words of the game.
///
/// The game cuts the path of the program at the last sign of Windows, to
/// find the folder of its data, so on Unix the path is written with the
/// signs of Windows.
pub(super) fn guest_file_name(path: &str) -> String {
    if cfg!(unix) {
        path.replace('/', "\\")
    } else {
        path.to_string()
    }
}

/// The path of a file the game writes, in the data folder of the
/// launcher.
///
/// The copy of the player is never touched: the last folders of the
/// path are made again inside the data folder.
pub(super) fn write_path(name: &str) -> std::path::PathBuf {
    let data = crate::data_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    let cwd = std::env::current_dir().unwrap_or_default();
    write_path_for(name, &data, &cwd)
}

pub(super) fn overlay_path(cpu: &Cpu, name: &str) -> std::path::PathBuf {
    let data = crate::data_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    let cwd = std::env::current_dir().unwrap_or_default();
    overlay_path_for(name, &data, &cwd, &game_root(cpu))
}

pub(super) fn overlay_path_for(
    name: &str,
    data: &std::path::Path,
    cwd: &std::path::Path,
    root: &std::path::Path,
) -> std::path::PathBuf {
    let candidate = write_path_for(name, data, cwd);
    if candidate.exists() {
        candidate
    } else {
        host_path(name, root, cwd)
    }
}

pub(super) fn split_path_parts(path: &str) -> Vec<&str> {
    path.split(['\\', '/'])
        .filter(|part| !part.is_empty() && *part != ".")
        .collect()
}

pub(super) fn is_absolute_guest_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    path.starts_with(['\\', '/'])
        || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
}

/// The folder of the copy of the game: the only place the game reads
/// from.
pub(super) fn game_root(cpu: &Cpu) -> std::path::PathBuf {
    let path = std::path::Path::new(&cpu.game_path);
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(|parent| parent.to_path_buf())
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
}

/// Turns a path of the game into a path of the machine.
///
/// The game speaks Windows: the words of a path are separated by '\\' and
/// a path can begin with the letter of a drive. On Windows the path of
/// the game is already a path of the machine. On Unix the copy of the
/// game is the only place the game reads from, so the path is counted
/// from that folder.
#[cfg(not(unix))]
pub(super) fn host_path(name: &str, _root: &std::path::Path, _cwd: &std::path::Path) -> std::path::PathBuf {
    std::path::PathBuf::from(name)
}

#[cfg(unix)]
pub(super) fn host_path(name: &str, root: &std::path::Path, cwd: &std::path::Path) -> std::path::PathBuf {
    host_path_unix(name, root, cwd)
}

/// The path of the machine, on Unix.
///
/// The game speaks Windows: its paths are counted from the folder of the
/// copy. The paths of the machine (the ones that begin with a slash) are
/// the paths they are.
#[cfg(any(unix, test))]
pub(super) fn host_path_unix(name: &str, root: &std::path::Path, cwd: &std::path::Path) -> std::path::PathBuf {
    if name.starts_with('/') {
        let parts: Vec<String> = split_path_parts(name)
            .into_iter()
            .map(str::to_string)
            .collect();
        return resolve_case(std::path::Path::new("/"), &parts);
    }
    let parts = game_parts(name, root, cwd);
    let base = if is_absolute_guest_path(name) { root } else { cwd };
    resolve_case(base, &parts)
}

/// The words of a path of the game, counted from the folder of the copy.
///
/// The absolute paths of the game begin with the folder of the program
/// ("\\home\\player\\Settlers 3\\Gfx\\file.dat"), so only the words
/// after it are of interest.
#[cfg(any(unix, test))]
pub(super) fn game_parts(name: &str, root: &std::path::Path, cwd: &std::path::Path) -> Vec<String> {
    let mut parts: Vec<String> = split_path_parts(name)
        .into_iter()
        .map(str::to_string)
        .collect();
    // The letter of the drive says nothing on the machine.
    if let Some(first) = parts.first() {
        let bytes = first.as_bytes();
        if bytes.len() == 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
            parts.remove(0);
        }
    }
    if !is_absolute_guest_path(name) {
        return parts;
    }
    for base in [root, cwd] {
        let text = base.to_string_lossy();
        let base_parts = split_path_parts(&text);
        if parts.len() >= base_parts.len()
            && parts[..base_parts.len()]
                .iter()
                .zip(base_parts.iter())
                .all(|(a, b)| a == b)
        {
            parts.drain(..base_parts.len());
            return parts;
        }
    }
    // The path begins with the name of the folder of the copy
    // ("C:\\Settlers 3\\Gfx\\file.dat").
    for base in [root, cwd] {
        let Some(last) = base.file_name().map(|name| name.to_string_lossy().to_string()) else {
            continue;
        };
        if parts.first().is_some_and(|part| part.eq_ignore_ascii_case(&last)) {
            parts.remove(0);
            return parts;
        }
    }
    parts
}

/// Finds a file or a folder by name, ignoring the case: the game writes
/// the names with another case than the copy of the game has them.
#[cfg(any(unix, test))]
pub(super) fn find_ignore_case(folder: &std::path::Path, name: &str) -> Option<std::path::PathBuf> {
    let entries = std::fs::read_dir(folder).ok()?;
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().eq_ignore_ascii_case(name) {
            return Some(entry.path());
        }
    }
    None
}

/// Finds the file of the machine that the game asks for.
///
/// Windows does not care for the case of a name, Linux does: the exact
/// name comes first, and the name with another case is the second try.
#[cfg(any(unix, test))]
pub(super) fn resolve_case(base: &std::path::Path, parts: &[String]) -> std::path::PathBuf {
    let mut path = base.to_path_buf();
    for part in parts {
        let exact = path.join(part);
        if exact.exists() {
            path = exact;
            continue;
        }
        path = find_ignore_case(&path, part).unwrap_or(exact);
    }
    path
}

pub(super) fn write_path_for(
    name: &str,
    data: &std::path::Path,
    cwd: &std::path::Path,
) -> std::path::PathBuf {
    let name_parts = split_path_parts(name);
    let cwd_text = cwd.to_string_lossy();
    let cwd_parts = split_path_parts(&cwd_text);

    let relative: Vec<&str> = if !cwd_parts.is_empty()
        && name_parts.len() > cwd_parts.len()
        && name_parts[..cwd_parts.len()]
            .iter()
            .zip(cwd_parts.iter())
            .all(|(a, b)| a.eq_ignore_ascii_case(b))
    {
        name_parts[cwd_parts.len()..].to_vec()
    } else if !is_absolute_guest_path(name) && !name_parts.is_empty() {
        name_parts
    } else {
        let len = name_parts.len();
        name_parts[len.saturating_sub(2)..].to_vec()
    };

    let mut out = data.to_path_buf();
    let parts: Vec<String> = relative
        .iter()
        .filter(|part| !part.contains(':'))
        .map(|part| part.trim_end_matches(|character| character == ' ' || character == '.').to_string())
        .filter(|part| !part.is_empty() && part != "." && part != "..")
        .collect();
    if parts.iter().any(|part| is_reserved_windows_device(part)) {
        return data.to_path_buf();
    }
    for (index, part) in parts.iter().enumerate() {
        // Align S3.EXE's `Save\` folder with recomplauncher.json's `{data}/saves`.
        if index == 0 && part.eq_ignore_ascii_case("save") {
            out.push("saves");
        } else {
            out.push(part);
        }
    }
    match (canonicalize_with_missing(data), canonicalize_with_missing(&out)) {
        (Some(root), Some(candidate)) if candidate.starts_with(&root) => out,
        _ => data.to_path_buf(),
    }
}

fn is_reserved_windows_device(part: &str) -> bool {
    let base = part
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches(|character| character == ' ' || character == '.');
    let upper = base.to_ascii_uppercase();
    matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || ["COM", "LPT"].iter().any(|prefix| {
            upper.strip_prefix(prefix).is_some_and(|number| {
                matches!(number, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³")
            })
        })
}

fn canonicalize_with_missing(path: &std::path::Path) -> Option<std::path::PathBuf> {
    let mut missing = Vec::new();
    let mut ancestor = path;
    loop {
        if std::fs::symlink_metadata(ancestor).is_ok() {
            let mut resolved = std::fs::canonicalize(ancestor).ok()?;
            for part in missing.iter().rev() {
                resolved.push(part);
            }
            return Some(resolved);
        }
        missing.push(ancestor.file_name()?.to_os_string());
        ancestor = ancestor.parent()?;
    }
}

pub(super) const FILETIME_UNIX_EPOCH_TICKS: u64 = 116_444_736_000_000_000;

pub(super) fn meta_filetime(meta: &std::fs::Metadata) -> u64 {
    let Ok(modified) = meta.modified() else {
        return 0;
    };
    let Ok(since_unix) = modified.duration_since(std::time::UNIX_EPOCH) else {
        return 0;
    };
    let ticks = since_unix
        .as_secs()
        .saturating_mul(10_000_000)
        .saturating_add((since_unix.subsec_nanos() / 100) as u64);
    FILETIME_UNIX_EPOCH_TICKS.saturating_add(ticks)
}

pub(super) fn filetime_to_systemtime(ft: u64) -> [u16; 8] {
    let unix_ticks = ft.saturating_sub(FILETIME_UNIX_EPOCH_TICKS);
    let total_ms = unix_ticks / 10_000;
    let ms = (total_ms % 1_000) as u16;
    let total_secs = total_ms / 1_000;
    let sec = (total_secs % 60) as u16;
    let total_mins = total_secs / 60;
    let min = (total_mins % 60) as u16;
    let total_hours = total_mins / 60;
    let hour = (total_hours % 24) as u16;
    let days = (total_hours / 24) as i64;
    let (year, month, day) = civil_from_days(days);
    let dow = (days + 4).rem_euclid(7) as u16; // 1970-01-01 was Thursday (4).
    [year as u16, month as u16, dow, day as u16, hour, min, sec, ms]
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_time_helpers_convert_valid_timestamp() {
        // 2024-01-01T12:34:56.789Z (Monday = 1).
        let secs = 19_723u64 * 86_400 + 12 * 3_600 + 34 * 60 + 56;
        let ft = FILETIME_UNIX_EPOCH_TICKS + secs * 10_000_000 + 789 * 10_000;
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let src = cpu.mem.alloc(8);
        let local = cpu.mem.alloc(8);
        let st = cpu.mem.alloc(16);
        cpu.mem.write_u32(src, ft as u32);
        cpu.mem.write_u32(src + 4, (ft >> 32) as u32);
        assert_eq!(
            dispatch(&mut cpu, "kernel32.dll", "FileTimeToLocalFileTime", &[src, local], 0),
            1
        );
        assert_eq!(cpu.mem.read_u32(local), ft as u32);
        assert_eq!(cpu.mem.read_u32(local + 4), (ft >> 32) as u32);
        assert_eq!(
            dispatch(&mut cpu, "kernel32.dll", "FileTimeToSystemTime", &[local, st], 0),
            1
        );
        let fields: Vec<u16> = (0..8).map(|i| cpu.mem.read_u16(st + i * 2)).collect();
        assert_eq!(fields, [2024, 1, 1, 1, 12, 34, 56, 789]);
    }


    #[test]
    fn the_game_gets_the_path_of_the_program_with_the_signs_of_windows() {
        // The game cuts the path of the program at the last sign of
        // Windows, to find the folder of its data.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.game_path = "/home/player/Settlers 3/S3.EXE".to_string();
        let buffer = cpu.mem.alloc(260);
        dispatch(
            &mut cpu,
            "kernel32.dll",
            "GetModuleFileNameA",
            &[0, buffer, 260],
            0x0050_0000,
        );
        let path = cpu.mem.read_cstr(buffer, 260);
        if cfg!(unix) {
            assert_eq!(path, "\\home\\player\\Settlers 3\\S3.EXE");
        } else {
            assert_eq!(path, "/home/player/Settlers 3/S3.EXE");
        }
    }


    #[test]
    fn a_path_of_the_machine_is_the_path_it_is() {
        // The paths of the machine are not counted from the folder of the
        // copy: they are the paths they are.
        let root = std::path::Path::new("/games/s3");
        let cwd = std::path::Path::new("/games/s3");
        let path = host_path_unix("/tmp/data/logs/trivarda.log", root, cwd);
        assert_eq!(
            path.to_string_lossy().replace('\\', "/"),
            "/tmp/data/logs/trivarda.log"
        );
    }

    #[test]
    fn windows_parent_components_with_trailing_spaces_cannot_escape_data() {
        let data = std::env::temp_dir().join(format!("s3-path-data-{}", std::process::id()));
        let cwd = std::path::Path::new("/game");
        let path = write_path_for(".. \\outside.sav", &data, cwd);
        assert_eq!(path, data.join("outside.sav"));
    }

    #[test]
    fn windows_reserved_device_components_are_rejected_after_normalization() {
        let data = std::env::temp_dir().join(format!("s3-device-data-{}", std::process::id()));
        let cwd = std::path::Path::new("/game");
        for device in [
            "CON", "con.txt", "PRN.log", "AUX", "NUL.dat", "COM1", "COM9.txt", "COM¹",
            "COM².log", "COM³", "LPT1", "LPT9.bak", "LPT¹", "LPT².txt", "LPT³",
            "CONIN$", "conout$.txt",
        ] {
            assert_eq!(write_path_for(device, &data, cwd), data, "{device}");
        }
    }


    #[test]
    fn the_words_of_a_path_of_the_game_are_counted_from_the_folder_of_the_copy() {
        let root = std::path::Path::new("/home/player/Settlers 3");
        // A relative path keeps its words.
        assert_eq!(
            game_parts("GFX\\Siedler3_00.dat", root, root),
            vec!["GFX", "Siedler3_00.dat"]
        );
        // The signs of the machine are the signs of the game.
        assert_eq!(
            game_parts("GFX/Siedler3_00.dat", root, root),
            vec!["GFX", "Siedler3_00.dat"]
        );
        // The letter of the drive says nothing: the copy of the game is
        // the only place the game reads from.
        assert_eq!(
            game_parts("C:\\Settlers 3\\GFX\\file.dat", root, root),
            vec!["GFX", "file.dat"]
        );
        // The absolute paths of the game begin with the folder of the
        // program.
        assert_eq!(
            game_parts("\\home\\player\\Settlers 3\\GFX\\file.dat", root, root),
            vec!["GFX", "file.dat"]
        );
    }


    #[test]
    fn a_file_written_with_another_case_is_found() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("s3-case-{}-{nonce}", std::process::id()));
        std::fs::create_dir_all(dir.join("GFX")).unwrap();
        std::fs::write(dir.join("GFX").join("Siedler3_00.dat"), b"x").unwrap();
        // The game writes the names with another case.
        assert_eq!(find_ignore_case(&dir, "gfx"), Some(dir.join("GFX")));
        assert_eq!(
            find_ignore_case(&dir.join("GFX"), "siedler3_00.dat"),
            Some(dir.join("GFX").join("Siedler3_00.dat"))
        );
        std::fs::remove_dir_all(&dir).ok();
    }


    #[cfg(unix)]
    #[test]
    fn a_file_of_the_game_is_found_with_another_case() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("s3-linux-{}-{nonce}", std::process::id()));
        std::fs::create_dir_all(root.join("GFX")).unwrap();
        let file = root.join("GFX").join("Siedler3_00.dat");
        std::fs::write(&file, b"x").unwrap();
        // The game asks with the signs of Windows and with another case.
        let asked = format!(
            "{}\\Gfx\\siedler3_00.dat",
            root.display().to_string().replace('/', "\\")
        );
        assert_eq!(host_path(&asked, &root, &root), file);
        std::fs::remove_dir_all(&root).ok();
    }

}
