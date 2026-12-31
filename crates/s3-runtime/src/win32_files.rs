//! The files the game opens, reads and writes.

use super::*;

pub(super) fn dispatch_files(cpu: &mut Cpu, dll: &str, name: &str, args: &[u32], _stack: u32) -> u32 {
    match (dll, name) {
        ("kernel32.dll", "CreateFileA") => create_file(cpu, args),
        ("kernel32.dll", "ReadFile") => read_file(cpu, args),
        ("kernel32.dll", "WriteFile") => write_file(cpu, args),
        ("kernel32.dll", "CloseHandle") => {
            cpu.close_file(args[0]);
            1
        }
        ("kernel32.dll", "SetFilePointer") => set_file_pointer(cpu, args),
        ("kernel32.dll", "GetFileSize") => get_file_size(cpu, args),
        ("kernel32.dll", "GetFileTime") => {
            let Some(ft) = cpu.with_file(args[0], |file, _| {
                file.metadata().ok().map(|meta| meta_filetime(&meta)).unwrap_or(0)
            }) else {
                cpu.last_error = 6; // ERROR_INVALID_HANDLE
                return 0;
            };
            let low = ft as u32;
            let high = (ft >> 32) as u32;
            for pointer in &args[1..4] {
                if *pointer != 0 {
                    cpu.mem.write_u32(*pointer, low);
                    cpu.mem.write_u32(*pointer + 4, high);
                }
            }
            1
        }
        ("kernel32.dll", "FileTimeToLocalFileTime") => {
            if args[0] != 0 && args[1] != 0 {
                let low = cpu.mem.read_u32(args[0]);
                let high = cpu.mem.read_u32(args[0] + 4);
                cpu.mem.write_u32(args[1], low);
                cpu.mem.write_u32(args[1] + 4, high);
                1
            } else {
                0
            }
        }
        ("kernel32.dll", "FileTimeToSystemTime") => {
            if args[0] != 0 && args[1] != 0 {
                let low = cpu.mem.read_u32(args[0]) as u64;
                let high = cpu.mem.read_u32(args[0] + 4) as u64;
                let st = filetime_to_systemtime(low | (high << 32));
                for (index, value) in st.iter().enumerate() {
                    cpu.mem.write_u16(args[1] + index as u32 * 2, *value);
                }
                1
            } else {
                0
            }
        }
        ("kernel32.dll", "FileTimeToDosDateTime") => {
            if args[0] != 0 {
                cpu.mem.write_u16(args[0], 0x4D21);
                cpu.mem.write_u16(args[0] + 2, 0);
            }
            1
        }
        ("kernel32.dll", "SetCurrentDirectoryA") => {
            let path = cpu.mem.read_cstr(args[0], 260);
            let root = game_root(cpu);
            let cwd = std::env::current_dir().unwrap_or_default();
            std::env::set_current_dir(host_path(&path, &root, &cwd)).is_ok() as u32
        }
        ("kernel32.dll", "HeapAlloc") => allocate(cpu, args[2], "HeapAlloc"),
        // shortcut: bump allocator never frees; acceptable until a guest session runs out of the 1 GiB heap.
        ("kernel32.dll", "HeapFree") => 1,
        ("kernel32.dll", "GetProcessHeap") => 0x0004_0000,
        ("kernel32.dll", "GlobalAlloc") | ("kernel32.dll", "LocalAlloc") => {
            allocate(cpu, args[1], "GlobalAlloc")
        }
        ("kernel32.dll", "GetFileAttributesA") => {
            let name = guest_path(cpu, args[0]);
            trace_file("attributes", &name);
            let path = overlay_path(cpu, &name);
            match std::fs::metadata(&path) {
                Ok(meta) => {
                    let mut attributes = 0;
                    if meta.is_dir() {
                        attributes |= 0x0000_0010;
                    }
                    if meta.permissions().readonly() {
                        attributes |= 0x0000_0001;
                    }
                    attributes
                }
                Err(_) => 0xffff_ffff,
            }
        }
        ("kernel32.dll", "GetDriveTypeA") => {
            let name = guest_path(cpu, args[0]);
            // The drives of the machine are fixed ones.
            let bytes = name.as_bytes();
            if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
                3
            } else {
                0
            }
        }
        ("kernel32.dll", "CreateDirectoryA") => {
            let name = guest_path(cpu, args[0]);
            trace_file("mkdir", &name);
            let path = write_path(&name);
            std::fs::create_dir_all(&path).is_ok() as u32
        }
        ("kernel32.dll", "DeleteFileA") => {
            // Only the files of the data folder go away: the copy of the
            // player stays untouched.
            let path = write_path(&guest_path(cpu, args[0]));
            std::fs::remove_file(&path).is_ok() as u32
        }
        ("kernel32.dll", "CopyFileA") => copy_file(cpu, args),
        ("kernel32.dll", "MoveFileA") => move_file(cpu, args),
        ("kernel32.dll", "FindFirstFileA") => find_first_file(cpu, args),
        ("kernel32.dll", "FindNextFileA") => find_next_file(cpu, args),
        ("kernel32.dll", "FindClose") => {
            let index = args[0].wrapping_sub(FIND_BASE) as usize;
            // The slot stays, so the handles of the other folders do
            // not move.
            if let Some(find) = cpu.finds.get_mut(index) {
                find.entries.clear();
                find.at = 0;
            }
            1
        }
        _ => win32_process::dispatch_process(cpu, dll, name, args, _stack),
    }
}

/// True when the block of the game holds the bytes we are asked to touch.
pub(super) fn inside(cpu: &Cpu, address: u32, size: u32) -> bool {
    let start = cpu.mem.base();
    address >= start
        && address
            .checked_add(size)
            .map(|end| end <= start + cpu.mem.size() as u32)
            .unwrap_or(false)
}

/// Puts a file of the game in the memory of the guest, as a mapping.
pub(super) fn map_view_of_file(cpu: &mut Cpu, args: &[u32]) -> u32 {
    let index = args[0].wrapping_sub(0x0000_A000) as usize;
    let handle = match cpu.mappings.get(index) {
        Some(handle) => *handle,
        None => return 0,
    };
    let mut data = cpu
        .with_file(handle, |file, _| {
            let mut data = Vec::new();
            let _ = file.read_to_end(&mut data);
            data
        })
        .unwrap_or_default();
    if data.is_empty() {
        return 0;
    }
    // The game takes the texts of the language of its own build: the
    // runtime gives it the ones of the language the player chose.
    crate::gfx_text::translate(
        &mut data,
        crate::registry::language_block(crate::game_language()),
    );
    let address = allocate(cpu, data.len() as u32, "MapViewOfFile");
    cpu.mem.write_bytes(address, &data);
    address
}

/// Gives memory to the game, and says who asked when there is none.
pub(super) fn allocate(cpu: &mut Cpu, size: u32, who: &str) -> u32 {
    if cpu.mem.room() < size {
        crate::no_room(cpu, size, who);
    }
    cpu.mem.alloc(size)
}

/// Gives memory to the game on the alignment asked for.
pub(super) fn allocate_aligned(cpu: &mut Cpu, size: u32, who: &str, align: u32) -> u32 {
    let needed = size.checked_add(align);
    if needed.is_none_or(|needed| cpu.mem.room() < needed) {
        crate::no_room(cpu, size, who);
    }
    cpu.mem.alloc_aligned(size, align)
}

/// Opens a file for the game. The game reads from its own folder and
/// writes into the data folder of the launcher, so the copy of the player
/// stays untouched.
pub(super) fn create_file(cpu: &mut Cpu, args: &[u32]) -> u32 {
    let name = guest_path(cpu, args[0]);
    let data = crate::data_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    let cwd = std::env::current_dir().unwrap_or_default();
    let root = game_root(cpu);
    create_file_with_roots(cpu, &name, args[1], args[4], &data, &cwd, &root)
}

pub(super) fn create_file_with_roots(
    cpu: &mut Cpu,
    name: &str,
    access: u32,
    disposition: u32,
    data: &std::path::Path,
    cwd: &std::path::Path,
    root: &std::path::Path,
) -> u32 {
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const GENERIC_READ: u32 = 0x8000_0000;
    let writing = access & GENERIC_WRITE != 0;
    trace_file(if writing { "create_write" } else { "create_read" }, name);
    let file = if writing {
        // The game writes in the data folder of the launcher: the copy
        // of the player stays untouched.
        let path = write_path_for(name, data, cwd);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut opts = std::fs::OpenOptions::new();
        opts.read(true).write(true);
        match disposition {
            1 => {
                opts.create_new(true); // CREATE_NEW
            }
            2 => {
                opts.create(true).truncate(true); // CREATE_ALWAYS
            }
            3 => {
                opts.create(false).truncate(false); // OPEN_EXISTING
            }
            4 => {
                opts.create(true).truncate(false); // OPEN_ALWAYS
            }
            5 => {
                opts.create(false).truncate(true); // TRUNCATE_EXISTING
            }
            _ => {
                opts.create(true).truncate(false);
            }
        }
        opts.open(&path)
    } else {
        let path = overlay_path_for(name, data, cwd, root);
        if access & GENERIC_READ != 0 {
            std::fs::File::open(&path)
        } else {
            std::fs::OpenOptions::new().read(true).open(&path)
        }
    };
    match file {
        Ok(file) => {
            cpu.last_error = 0;
            cpu.open_file(file)
        }
        Err(error) => {
            cpu.last_error = match error.kind() {
                std::io::ErrorKind::NotFound => 2,      // ERROR_FILE_NOT_FOUND
                std::io::ErrorKind::AlreadyExists => 80, // ERROR_FILE_EXISTS
                _ => 5,                                  // ERROR_ACCESS_DENIED
            };
            0xffff_ffff
        }
    }
}

/// Reads a file of the game into its memory.
pub(super) fn read_file(cpu: &mut Cpu, args: &[u32]) -> u32 {
    const ERROR_INVALID_HANDLE: u32 = 6;
    const ERROR_READ_FAULT: u32 = 30;
    let handle = args[0];
    let buffer = args[1];
    let wanted = args[2] as usize;
    let read_pointer = args[3];
    let result = cpu.with_file(handle, |file, memory| {
        let mut bytes = vec![0u8; wanted];
        let count = file.read(&mut bytes)?;
        if count > 0 {
            memory.write_bytes(buffer, &bytes[..count]);
        }
        Ok::<usize, std::io::Error>(count)
    });
    let (success, count) = match result {
        Some(Ok(count)) => (1, count as u32),
        Some(Err(_)) => {
            cpu.last_error = ERROR_READ_FAULT;
            (0, 0)
        }
        None => {
            cpu.last_error = ERROR_INVALID_HANDLE;
            (0, 0)
        }
    };
    if read_pointer != 0 {
        cpu.mem.write_u32(read_pointer, count);
    }
    success
}

/// Writes from the memory of the game into a file.
pub(super) fn write_file(cpu: &mut Cpu, args: &[u32]) -> u32 {
    let handle = args[0];
    let buffer = args[1];
    let wanted = args[2] as usize;
    let written_pointer = args[3];
    let result = cpu.with_file(handle, |file, memory| {
        let bytes = memory.bytes(buffer, wanted);
        write_counted(file, bytes)
    });
    finish_write(cpu, written_pointer, result)
}

fn finish_write(cpu: &mut Cpu, written_pointer: u32, result: Option<(usize, std::io::Result<()>)>) -> u32 {
    let (success, count) = match result {
        Some((count, Ok(()))) => (1, count as u32),
        Some((count, Err(_))) => {
            cpu.last_error = 29;
            (0, count as u32)
        }
        None => {
            cpu.last_error = 6;
            (0, 0)
        }
    };
    if written_pointer != 0 {
        cpu.mem.write_u32(written_pointer, count);
    }
    success
}

fn write_counted(writer: &mut impl std::io::Write, bytes: &[u8]) -> (usize, std::io::Result<()>) {
    let mut written = 0;
    while written < bytes.len() {
        match writer.write(&bytes[written..]) {
            Ok(0) => return (written, Err(std::io::ErrorKind::WriteZero.into())),
            Ok(count) => written += count,
            Err(error) => return (written, Err(error)),
        }
    }
    (written, Ok(()))
}

/// Moves the pointer of a file of the game and returns the new low DWORD.
pub(super) fn set_file_pointer(cpu: &mut Cpu, args: &[u32]) -> u32 {
    use std::io::{Seek, SeekFrom};

    const INVALID_HANDLE: u32 = 6;
    const SEEK_ERROR: u32 = 25;
    const INVALID_PARAMETER: u32 = 87;
    const NEGATIVE_SEEK: u32 = 131;
    let [handle, low, high_pointer, method] = [args[0], args[1], args[2], args[3]];
    let distance = if high_pointer == 0 {
        i64::from(low as i32)
    } else {
        (i64::from(cpu.mem.read_u32(high_pointer)) << 32) | i64::from(low)
    };
    let position = cpu.with_file(handle, |file, _| {
        let base = match method {
            0 => 0,
            1 => file.stream_position().map_err(|_| SEEK_ERROR)?,
            2 => file.metadata().map_err(|_| SEEK_ERROR)?.len(),
            _ => return Err(INVALID_PARAMETER),
        };
        let position = base.checked_add_signed(distance).ok_or(if distance < 0 {
            NEGATIVE_SEEK
        } else {
            INVALID_PARAMETER
        })?;
        if position > i64::MAX as u64 || (high_pointer == 0 && position > u64::from(u32::MAX)) {
            return Err(INVALID_PARAMETER);
        }
        file.seek(SeekFrom::Start(position)).map_err(|_| SEEK_ERROR)
    });
    match position.unwrap_or(Err(INVALID_HANDLE)) {
        Ok(position) => {
            if high_pointer != 0 {
                cpu.mem.write_u32(high_pointer, (position >> 32) as u32);
            }
            cpu.last_error = 0;
            position as u32
        }
        Err(error) => {
            cpu.last_error = error;
            u32::MAX
        }
    }
}

/// The size of a file of the game.
pub(super) fn get_file_size(cpu: &mut Cpu, args: &[u32]) -> u32 {
    let handle = args[0];
    let result = cpu.with_file(handle, |file, _| file.metadata().map(|data| data.len()).unwrap_or(0));
    result.unwrap_or(0) as u32
}

/// The system-message cases used by the guest's Windows error reporter.
pub(super) fn format_system_message(cpu: &mut Cpu, args: &[u32]) -> u32 {
    const FROM_SYSTEM: u32 = 0x1000;
    const ALLOCATE_BUFFER: u32 = 0x0100;
    const IGNORE_INSERTS: u32 = 0x0200;
    let [flags, _, id, language, buffer, size, _, ..] = args else {
        cpu.last_error = 87;
        return 0;
    };
    if flags & FROM_SYSTEM == 0
        || flags & !(FROM_SYSTEM | ALLOCATE_BUFFER | IGNORE_INSERTS) != 0
    {
        cpu.last_error = 87; // ERROR_INVALID_PARAMETER
        return 0;
    }
    if !matches!(*language, 0 | 0x0400 | 0x0800 | 0x0409) {
        cpu.last_error = 1815; // ERROR_RESOURCE_LANG_NOT_FOUND
        return 0;
    }
    let text = match id {
        0 => "The operation completed successfully.\r\n",
        2 => "The system cannot find the file specified.\r\n",
        3 => "The system cannot find the path specified.\r\n",
        5 => "Access is denied.\r\n",
        _ => {
            cpu.last_error = 317; // ERROR_MR_MID_NOT_FOUND
            return 0;
        }
    };
    let length = text.len() as u32;
    let destination = if flags & ALLOCATE_BUFFER != 0 {
        if bad_pointer(cpu, *buffer, 4) != 0 || *size > 128 * 1024 {
            cpu.last_error = 87;
            return 0;
        }
        let address = cpu.mem.alloc((length + 1).max(*size));
        cpu.mem.write_u32(*buffer, address);
        address
    } else {
        if *size <= length {
            cpu.last_error = 122; // ERROR_INSUFFICIENT_BUFFER
            return 0;
        }
        if bad_pointer(cpu, *buffer, length + 1) != 0 {
            cpu.last_error = 87;
            return 0;
        }
        *buffer
    };
    write_string(cpu, destination, length + 1, text)
}

/// Writes a string into the buffer of the game and returns its length.
pub(super) fn write_string(cpu: &mut Cpu, buffer: u32, size: u32, text: &str) -> u32 {
    if buffer == 0 {
        return text.len() as u32;
    }
    let bytes = text.as_bytes();
    let count = (bytes.len() as u32).min(size.saturating_sub(1));
    cpu.mem.write_bytes(buffer, &bytes[..count as usize]);
    cpu.mem.write_u8(buffer + count, 0);
    count
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_pointer_returns_the_position_and_sign_extends_backwards_seeks() {
        let path = std::env::temp_dir().join(format!("trivarda-seek-{}.test", std::process::id()));
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let file = std::fs::OpenOptions::new().read(true).write(true).create_new(true).open(&path).unwrap();
        let handle = cpu.open_file(file);
        let forward = set_file_pointer(&mut cpu, &[handle, 20, 0, 0]);
        let back = set_file_pointer(&mut cpu, &[handle, (-8i32) as u32, 0, 1]);
        let invalid = set_file_pointer(&mut cpu, &[handle, (-13i32) as u32, 0, 1]);
        let error = cpu.last_error;
        let high = cpu.mem.alloc(4);
        cpu.mem.write_u32(high, 1);
        let wide = set_file_pointer(&mut cpu, &[handle, 4, high, 0]);
        let upper = cpu.mem.read_u32(high);
        let repeat = set_file_pointer(&mut cpu, &[handle, 0, 0, 1]);
        cpu.close_file(handle);
        std::fs::remove_file(path).unwrap();

        assert_eq!((forward, back), (20, 12));
        assert_eq!((invalid, error), (u32::MAX, 131));
        assert_eq!((wide, upper), (4, 1));
        assert_eq!(repeat, u32::MAX);
    }


    #[test]
    fn data_dir_overlay_supports_save_overwrite_list_and_reload() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("s3-save-overlay-{}-{nonce}", std::process::id()));
        let game = root.join("game");
        let data = root.join("data");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::create_dir_all(&data).unwrap();

        let save_guest = format!("{}\\Save\\slot1.sav", game.display());
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        // Write initial 10-byte save (GENERIC_WRITE, CREATE_ALWAYS = 2).
        let h1 = create_file_with_roots(&mut cpu, &save_guest, 0x4000_0000, 2, &data, &game, &game);
        assert_ne!(h1, 0xffff_ffff);
        let buf = cpu.mem.alloc_string("0123456789");
        let written = cpu.mem.alloc(4);
        write_file(&mut cpu, &[h1, buf, 10, written]);
        cpu.close_file(h1);

        // Overwrite with shorter 4-byte save and confirm truncation.
        let h2 = create_file_with_roots(&mut cpu, &save_guest, 0x4000_0000, 2, &data, &game, &game);
        assert_ne!(h2, 0xffff_ffff);
        let short = cpu.mem.alloc_string("ABCD");
        write_file(&mut cpu, &[h2, short, 4, written]);
        cpu.close_file(h2);

        // Save must live under {data}/saves/slot1.sav and never touch game dir.
        assert!(!game.join("Save").exists());
        assert!(data.join("saves").join("slot1.sav").is_file());

        // List sees the save with exact size 4 and a non-zero FILETIME.
        let pattern = format!("{}\\Save\\*.sav", game.display());
        let found = list_folder_with_roots(&pattern, &data, &game, &game);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "slot1.sav");
        assert_eq!(found[0].size, 4);
        assert!(found[0].modified > FILETIME_UNIX_EPOCH_TICKS);

        // Read back through overlay returns exact 4 bytes ("ABCD").
        let hr = create_file_with_roots(&mut cpu, &save_guest, 0x8000_0000, 3, &data, &game, &game);
        assert_ne!(hr, 0xffff_ffff);
        let out = cpu.mem.alloc(16);
        let read_n = cpu.mem.alloc(4);
        read_file(&mut cpu, &[hr, out, 16, read_n]);
        cpu.close_file(hr);
        assert_eq!(cpu.mem.read_u32(read_n), 4);
        assert_eq!(cpu.mem.read_bytes(out, 4), b"ABCD");

        let _ = std::fs::remove_dir_all(&root);
    }


    #[test]
    fn a_write_of_the_game_lands_in_the_data_folder() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("s3-write-{}-{nonce}", std::process::id()));
        let game = root.join("game");
        let data = root.join("data");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::create_dir_all(&data).unwrap();
        // The game writes with the signs of Windows.
        let asked = format!("{}\\Save\\slot1.sav", game.display());
        let path = write_path_for(&asked, &data, &game);
        assert_eq!(path, data.join("saves").join("slot1.sav"));
        // The copy of the player stays untouched.
        assert!(!game.join("Save").exists());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn format_message_allocates_a_guest_buffer_for_system_message_zero() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let output = 0x0050_1000;
        let message = "The operation completed successfully.\r\n";
        let count = dispatch(
            &mut cpu, "kernel32.dll", "FormatMessageA",
            &[0x1100, 0, 0, 0x0400, output, 0, 0], 0,
        );
        assert_eq!(count, message.len() as u32);
        let pointer = cpu.mem.read_u32(output);
        assert_ne!(pointer, 0);
        assert_eq!(cpu.mem.read_cstr(pointer, 256), message);
        assert_eq!(cpu.mem.read_u8(pointer + count), 0);
    }


    #[test]
    fn format_message_preserves_the_output_on_unknown_message_and_small_buffer() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let output = 0x0050_1000;
        cpu.mem.write_u32(output, 0x1234_5678);
        let n = dispatch(&mut cpu, "kernel32.dll", "FormatMessageA",
            &[0x1100, 0, 0xDEAD_BEEF, 0, output, 0, 0], 0);
        assert_eq!((n, cpu.last_error), (0, 317));
        assert_eq!(cpu.mem.read_u32(output), 0x1234_5678);
        let n = dispatch(&mut cpu, "kernel32.dll", "FormatMessageA",
            &[0x1000, 0, 0, 0, output, 4, 0], 0);
        assert_eq!((n, cpu.last_error), (0, 122));
        assert_eq!(cpu.mem.read_u32(output), 0x1234_5678);
    }


    #[test]
    fn a_string_goes_into_the_buffer_of_the_game() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let length = write_string(&mut cpu, 0x0050_1000, 64, "C:\\Windows");
        assert_eq!(length, 10);
        assert_eq!(cpu.mem.read_cstr(0x0050_1000, 32), "C:\\Windows");
    }
}
#[cfg(test)]
#[path = "win32_files/partial_write_tests.rs"]
mod partial_write_tests;
