//! The folders the game looks at and the files it finds in them.

use super::*;


/// Moves a file of the game into the data folder of the launcher.
///
/// The game moves the files of the CD to the disk: they are copied,
/// and the copy of the player stays where it is.
pub(super) fn move_file(cpu: &mut Cpu, args: &[u32]) -> u32 {
    let from = guest_path(cpu, args[0]);
    let to = write_path(&guest_path(cpu, args[1]));
    if to.exists() {
        // It is already there: the game does it again every time.
        return 1;
    }
    if let Some(parent) = to.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let root = game_root(cpu);
    let cwd = std::env::current_dir().unwrap_or_default();
    let Some(source) = source_of(&host_path(&from, &root, &cwd)) else {
        trace_file("move", &from);
        return 0;
    };
    trace_file("move", &source.display().to_string());
    std::fs::copy(&source, &to).is_ok() as u32
}

/// The file the game asks for, when the name of the mission is not
/// the name of the file.
///
/// The game asks for the maps of the multiplayer with the name of the
/// mission ("448-2-Island 3.map"), while the copy of the game has
/// them with the name of the file ("448-2-island_3.map"). The name of
/// a file of Windows does not care for the case, and for the game the
/// signs between the words are the same one.
pub(super) fn source_of(path: &std::path::Path) -> Option<std::path::PathBuf> {
    if path.exists() {
        return Some(path.to_path_buf());
    }
    let folder = path.parent()?;
    let wanted = same_name(path.file_name()?.to_str()?);
    let mut found = None;
    for entry in std::fs::read_dir(folder).ok()? {
        let Ok(entry) = entry else { continue };
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if same_name(name) == wanted {
            found = Some(entry.path());
            break;
        }
    }
    found
}

/// The name of a file, as the game asks for it: the case does not
/// matter, and the signs between the words are the same one.
pub(super) fn same_name(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .map(|c| match c {
            '-' | '_' | ' ' => '_',
            other => other,
        })
        .collect()
}

/// Copies a file of the game into the data folder of the launcher.
pub(super) fn copy_file(cpu: &mut Cpu, args: &[u32]) -> u32 {
    let from = guest_path(cpu, args[0]);
    let to = write_path(&guest_path(cpu, args[1]));
    if args[2] != 0 && to.exists() {
        return 0;
    }
    if let Some(parent) = to.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    trace_file("copy", &from);
    let root = game_root(cpu);
    let cwd = std::env::current_dir().unwrap_or_default();
    std::fs::copy(host_path(&from, &root, &cwd), &to).is_ok() as u32
}

/// Looks in a folder and gives the first entry, the way Windows does.
pub(super) fn find_first_file(cpu: &mut Cpu, args: &[u32]) -> u32 {
    let pattern = guest_path(cpu, args[0]);
    trace_file("find", &pattern);
    let entries = list_folder(cpu, &pattern);
    if entries.is_empty() {
        cpu.last_error = 2; // ERROR_FILE_NOT_FOUND.
        return 0xffff_ffff;
    }
    write_found(cpu, args[1], &entries[0]);
    cpu.finds.push(crate::Find { entries, at: 1 });
    FIND_BASE + cpu.finds.len() as u32 - 1
}

/// Gives the next entry of the folder the game is looking at.
pub(super) fn find_next_file(cpu: &mut Cpu, args: &[u32]) -> u32 {
    let index = args[0].wrapping_sub(FIND_BASE) as usize;
    let entry = match cpu.finds.get_mut(index) {
        Some(find) if find.at < find.entries.len() => {
            let entry = find.entries[find.at].clone();
            find.at += 1;
            entry
        }
        Some(_) => {
            cpu.last_error = 18; // ERROR_NO_MORE_FILES.
            return 0;
        }
        None => {
            cpu.last_error = 6; // ERROR_INVALID_HANDLE.
            return 0;
        }
    };
    write_found(cpu, args[1], &entry);
    1
}

/// Writes an entry of a folder in the structure of the game.
pub(super) fn write_found(cpu: &mut Cpu, pointer: u32, entry: &crate::Found) {
    if pointer == 0 {
        return;
    }
    let mut attributes = 0;
    if entry.directory {
        attributes |= 0x0000_0010;
    }
    cpu.mem.write_u32(pointer, attributes);
    for offset in [4, 12] {
        cpu.mem.write_u32(pointer + offset, 0);
        cpu.mem.write_u32(pointer + offset + 4, 0);
    }
    // ftLastWriteTime sits at +20 (low DWORD) and +24 (high DWORD).
    cpu.mem.write_u32(pointer + 20, entry.modified as u32);
    cpu.mem.write_u32(pointer + 24, (entry.modified >> 32) as u32);
    cpu.mem.write_u32(pointer + 28, 0);
    cpu.mem.write_u32(pointer + 32, entry.size);
    cpu.mem.write_u32(pointer + 36, 0);
    cpu.mem.write_u32(pointer + 40, 0);
    let bytes = entry.name.as_bytes();
    let count = bytes.len().min(259);
    cpu.mem.write_bytes(pointer + 44, &bytes[..count]);
    cpu.mem.write_u8(pointer + 44 + count as u32, 0);
}

/// The entries of a folder that match the mask of the game.
pub(super) fn list_folder(cpu: &Cpu, pattern: &str) -> Vec<crate::Found> {
    let data = crate::data_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    let cwd = std::env::current_dir().unwrap_or_default();
    list_folder_with_roots(pattern, &data, &cwd, &game_root(cpu))
}

pub(super) fn list_folder_with_roots(
    pattern: &str,
    data: &std::path::Path,
    cwd: &std::path::Path,
    root: &std::path::Path,
) -> Vec<crate::Found> {
    let (folder, mask) = match pattern.rfind(['\\', '/']) {
        Some(at) => (&pattern[..at], &pattern[at + 1..]),
        None => (".", pattern),
    };
    let mut found = Vec::new();
    // The game asks for one file with its whole path: Windows gives the
    // file back, and not the folder it is in.
    if !mask.contains('*') && !mask.contains('?') {
        let path = overlay_path_for(pattern, data, cwd, root);
        if !path.is_file() {
            return found;
        }
        let meta = std::fs::metadata(&path).ok();
        found.push(crate::Found {
            name: mask.to_string(),
            directory: false,
            size: meta.as_ref().map(|meta| meta.len() as u32).unwrap_or(0),
            modified: meta.as_ref().map(meta_filetime).unwrap_or(0),
        });
        return found;
    }
    let mut merged: std::collections::BTreeMap<String, crate::Found> =
        std::collections::BTreeMap::new();
    let game_dir = host_path(folder, root, cwd);
    let overlay_dir = write_path_for(folder, data, cwd);
    let dirs = if overlay_dir == game_dir {
        vec![game_dir]
    } else {
        vec![game_dir, overlay_dir]
    };
    let mut added_pseudo = false;
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        if !added_pseudo {
            added_pseudo = true;
            for name in [".", ".."] {
                if matches_mask(name, mask) {
                    merged.insert(
                        name.to_string(),
                        crate::Found {
                            name: name.to_string(),
                            directory: true,
                            size: 0,
                            modified: 0,
                        },
                    );
                }
            }
        }
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !matches_mask(&name, mask) {
                continue;
            }
            let meta = entry.metadata().ok();
            let entry_found = crate::Found {
                name: name.clone(),
                directory: meta.as_ref().map(|meta| meta.is_dir()).unwrap_or(false),
                size: meta.as_ref().map(|meta| meta.len() as u32).unwrap_or(0),
                modified: meta.as_ref().map(meta_filetime).unwrap_or(0),
            };
            // Later `overlay_dir` entries override `game_dir` entries.
            merged.insert(name.to_ascii_lowercase(), entry_found);
        }
    }
    let mut values: Vec<crate::Found> = merged.into_values().collect();
    values.sort_by(|a, b| a.name.cmp(&b.name));
    values
}

/// Says if a name matches the mask of the game, where * and ? count.
pub(super) fn matches_mask(name: &str, mask: &str) -> bool {
    let name: Vec<char> = name.to_lowercase().chars().collect();
    let mask: Vec<char> = mask.to_lowercase().chars().collect();
    let (mut n, mut m) = (0, 0);
    let (mut star, mut mark) = (None, 0);
    while n < name.len() {
        if m < mask.len() && (mask[m] == '?' || mask[m] == name[n]) {
            n += 1;
            m += 1;
        } else if m < mask.len() && mask[m] == '*' {
            star = Some(m);
            mark = n;
            m += 1;
        } else if let Some(at) = star {
            m = at + 1;
            mark += 1;
            n = mark;
        } else {
            return false;
        }
    }
    while m < mask.len() && mask[m] == '*' {
        m += 1;
    }
    m == mask.len()
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_masks_of_the_game_are_matched() {
        assert!(matches_mask("siedler3_00.dat", "*.dat"));
        assert!(matches_mask("S3.EXE", "*.EXE"));
        assert!(!matches_mask("siedler3_00.dat", "*.gfx"));
        assert!(matches_mask("abc", "a?c"));
        assert!(matches_mask("anything", "*"));
        assert!(!matches_mask("abc", "abc.d"));
    }

    #[test]
    fn a_map_mask_returns_only_matching_files() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("s3-map-find-{}-{nonce}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let matching = dir.join("Beginner.MAP");
        let other = dir.join("notes.txt");
        std::fs::write(&matching, b"map").unwrap();
        std::fs::write(&other, b"notes").unwrap();

        let path = dir.join("*.map").to_string_lossy().into_owned();
        let cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let found = list_folder(&cpu, &path);
        std::fs::remove_file(matching).unwrap();
        std::fs::remove_file(other).unwrap();
        std::fs::remove_dir(dir).unwrap();

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "Beginner.MAP");
        assert!(!found[0].directory);
        assert_eq!(found[0].size, 3);
    }


    #[test]
    fn find_next_file_reports_success_and_end_of_search() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let output = cpu.mem.alloc(320);
        cpu.finds.push(crate::Find {
            entries: vec![crate::Found {
                name: "Second.MAP".to_string(),
                directory: false,
                size: 12,
                modified: 0,
            }],
            at: 0,
        });

        assert_eq!(find_next_file(&mut cpu, &[FIND_BASE, output]), 1);
        assert_eq!(cpu.mem.read_cstr(output + 44, 260), "Second.MAP");
        assert_eq!(find_next_file(&mut cpu, &[FIND_BASE, output]), 0);
        assert_eq!(cpu.last_error, 18); // ERROR_NO_MORE_FILES.
        assert_eq!(find_next_file(&mut cpu, &[0, output]), 0);
        assert_eq!(cpu.last_error, 6); // ERROR_INVALID_HANDLE.
    }


    #[test]
    fn a_file_with_the_name_of_the_mission_is_found() {
        let dir = std::env::temp_dir().join("s3-name-test");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("448-2-island_3.map");
        std::fs::write(&file, b"x").unwrap();
        let asked = dir.join("448-2-Island 3.map");
        assert_eq!(source_of(&asked), Some(file.clone()));
        std::fs::remove_file(&file).unwrap();
    }


}
