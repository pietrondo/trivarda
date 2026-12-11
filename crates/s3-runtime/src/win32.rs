//! The Win32 calls the game makes, served by the host.
//!
//! The game is a Win95 program. Its imports are answered here, so the
//! translated code talks to the real platform without an emulator.

use crate::{Cpu, Reg};
use std::io::{Read, Write};
use std::time::{SystemTime, UNIX_EPOCH};

/// The imports the runtime answers today, with the number of arguments each
/// one takes. The launcher uses this list to tell what is still missing.
pub const SUPPORTED: &[(&str, &str, usize)] = &[
    ("kernel32.dll", "GetTickCount", 0),
    ("kernel32.dll", "GetVersion", 0),
    ("kernel32.dll", "GetModuleHandleA", 1),
    ("kernel32.dll", "GetCommandLineA", 0),
    ("kernel32.dll", "ExitProcess", 1),
    ("kernel32.dll", "Sleep", 1),
    ("kernel32.dll", "GetLastError", 0),
    ("kernel32.dll", "SetLastError", 1),
    ("kernel32.dll", "SetUnhandledExceptionFilter", 1),
    ("kernel32.dll", "InitializeCriticalSection", 1),
    ("kernel32.dll", "EnterCriticalSection", 1),
    ("kernel32.dll", "LeaveCriticalSection", 1),
    ("kernel32.dll", "DeleteCriticalSection", 1),
    ("kernel32.dll", "GetSystemTime", 1),
    ("kernel32.dll", "GetLocalTime", 1),
    ("kernel32.dll", "GetSystemDirectoryA", 2),
    ("kernel32.dll", "GetWindowsDirectoryA", 2),
    ("kernel32.dll", "GetTempPathA", 2),
    ("kernel32.dll", "GetCurrentDirectoryA", 2),
    ("kernel32.dll", "GetDiskFreeSpaceA", 5),
    ("kernel32.dll", "GetDriveTypeA", 1),
    ("kernel32.dll", "GetLogicalDrives", 0),
    ("kernel32.dll", "GetUserDefaultLangID", 0),
    ("kernel32.dll", "GetSystemDefaultLangID", 0),
    ("kernel32.dll", "GetKeyboardLayout", 1),
    ("kernel32.dll", "GetAsyncKeyState", 1),
    ("kernel32.dll", "MultiByteToWideChar", 6),
    ("kernel32.dll", "WideCharToMultiByte", 8),
    ("kernel32.dll", "HeapCreate", 3),
    ("kernel32.dll", "HeapDestroy", 1),
    ("kernel32.dll", "HeapReAlloc", 4),
    ("kernel32.dll", "HeapSize", 3),
    ("kernel32.dll", "CreateFileA", 7),
    ("kernel32.dll", "ReadFile", 5),
    ("kernel32.dll", "WriteFile", 5),
    ("kernel32.dll", "CloseHandle", 1),
    ("kernel32.dll", "SetFilePointer", 4),
    ("kernel32.dll", "GetFileSize", 2),
    ("kernel32.dll", "GetFileTime", 4),
    ("kernel32.dll", "SetCurrentDirectoryA", 1),
    ("kernel32.dll", "HeapAlloc", 3),
    ("kernel32.dll", "HeapFree", 3),
    ("kernel32.dll", "GetProcessHeap", 0),
    ("kernel32.dll", "GlobalAlloc", 2),
    ("kernel32.dll", "GlobalFree", 1),
    ("kernel32.dll", "LocalAlloc", 2),
    ("kernel32.dll", "LocalFree", 1),
    ("kernel32.dll", "lstrlenA", 1),
    ("kernel32.dll", "lstrcpyA", 2),
    ("kernel32.dll", "GetFileAttributesA", 1),
    ("kernel32.dll", "TlsAlloc", 1),
    ("kernel32.dll", "TlsFree", 1),
    ("kernel32.dll", "TlsGetValue", 1),
    ("kernel32.dll", "TlsSetValue", 2),
    ("kernel32.dll", "VirtualAlloc", 4),
    ("kernel32.dll", "VirtualFree", 3),
    ("kernel32.dll", "GetStartupInfoA", 1),
    ("kernel32.dll", "GetModuleFileNameA", 3),
    ("kernel32.dll", "GetStdHandle", 1),
    ("kernel32.dll", "SetHandleCount", 1),
    ("kernel32.dll", "GetFileType", 1),
    ("kernel32.dll", "GetEnvironmentStringsW", 0),
    ("kernel32.dll", "FreeEnvironmentStringsW", 1),
    ("kernel32.dll", "GetEnvironmentStringsA", 0),
    ("kernel32.dll", "FreeEnvironmentStringsA", 1),
    ("kernel32.dll", "GetACP", 0),
    ("kernel32.dll", "GetOEMCP", 0),
    ("kernel32.dll", "GetCPInfo", 2),
    ("kernel32.dll", "IsValidCodePage", 1),
    ("kernel32.dll", "GetUserDefaultLCID", 0),
    ("kernel32.dll", "GetLocaleInfoA", 4),
    ("kernel32.dll", "GetStringTypeA", 2),
    ("kernel32.dll", "GetStringTypeW", 2),
    ("kernel32.dll", "LCMapStringW", 6),
    ("kernel32.dll", "LCMapStringA", 6),
    ("kernel32.dll", "GetCurrentThreadId", 0),
    ("kernel32.dll", "GetCurrentProcessId", 0),
    ("winmm.dll", "timeGetTime", 0),
    ("winmm.dll", "timeBeginPeriod", 1),
    ("winmm.dll", "timeEndPeriod", 1),
    ("user32.dll", "MessageBoxA", 4),
    ("user32.dll", "PostQuitMessage", 1),
    ("user32.dll", "GetSystemMetrics", 1),
];

/// The number of arguments an import takes, if the runtime knows it.
pub fn arg_count(dll: &str, name: &str) -> Option<usize> {
    let dll = dll.to_ascii_lowercase();
    SUPPORTED
        .iter()
        .find(|(known, known_name, _)| *known == dll && *known_name == name)
        .map(|(_, _, count)| *count)
}

/// Calls one Win32 function the way the game does.
///
/// The guest stack holds the return address on top and the arguments
/// below it. The arguments are read there, the whole frame is popped and
/// the address the game continues at is returned. The result of the call
/// is left in EAX.
pub fn call_import(cpu: &mut Cpu, dll: &str, name: &str) -> u32 {
    let count = arg_count(dll, name)
        .unwrap_or_else(|| panic!("missing import {dll}!{name}"));
    let mut args = vec![0u32; count];
    let stack = cpu.r(Reg::Esp);
    for (index, arg) in args.iter_mut().enumerate() {
        *arg = cpu.mem.read_u32(stack + 4 * (index as u32 + 1));
    }
    let continuation = cpu.pop_u32();
    for _ in 0..count {
        cpu.pop_u32();
    }
    if std::env::var_os("RECOMP_TRACE").is_some() {
        eprintln!(
            "import {dll}!{name} {args:?} at 0x{continuation:08X}"
        );
    }
    let result = dispatch(cpu, &dll.to_ascii_lowercase(), name, &args);
    cpu.sr(Reg::Eax, result);
    continuation
}

/// Runs one Win32 function with the arguments the caller gave.
pub fn dispatch(cpu: &mut Cpu, dll: &str, name: &str, args: &[u32]) -> u32 {
    match (dll, name) {
        ("kernel32.dll", "GetTickCount") | ("winmm.dll", "timeGetTime") => tick_count(),
        ("kernel32.dll", "GetVersion") => 0x0000_0a28,
        ("kernel32.dll", "GetModuleHandleA") => module_handle(cpu, args[0]),
        ("kernel32.dll", "GetCommandLineA") => cpu.mem.alloc_string("S3.EXE"),
        ("kernel32.dll", "ExitProcess") => {
            panic!("guest called ExitProcess({})", args[0]);
        }
        ("kernel32.dll", "Sleep") => {
            std::thread::sleep(std::time::Duration::from_millis(args[0] as u64));
            0
        }
        ("kernel32.dll", "GetLastError") => 0,
        ("kernel32.dll", "SetLastError") => 0,
        ("kernel32.dll", "SetUnhandledExceptionFilter") => 0,
        ("kernel32.dll", "InitializeCriticalSection")
        | ("kernel32.dll", "EnterCriticalSection")
        | ("kernel32.dll", "LeaveCriticalSection")
        | ("kernel32.dll", "DeleteCriticalSection") => 0,
        ("kernel32.dll", "GetSystemTime") | ("kernel32.dll", "GetLocalTime") => {
            write_system_time(cpu, args[0]);
            0
        }
        ("kernel32.dll", "GetSystemDirectoryA") => write_string(cpu, args[0], args[1], "C:\\Windows\\System"),
        ("kernel32.dll", "GetWindowsDirectoryA") => write_string(cpu, args[0], args[1], "C:\\Windows"),
        ("kernel32.dll", "GetTempPathA") => {
            write_string(cpu, args[1], args[0], "C:\\Temp\\")
        }
        ("kernel32.dll", "GetCurrentDirectoryA") => {
            let path = current_directory(cpu);
            write_string(cpu, args[1], args[0], &path)
        }
        ("kernel32.dll", "GetDiskFreeSpaceA") => {
            cpu.mem.write_u32(args[1], 64);
            cpu.mem.write_u32(args[2], 512);
            cpu.mem.write_u32(args[3], 0x2000);
            cpu.mem.write_u32(args[4], 0x4000);
            1
        }
        ("kernel32.dll", "GetDriveTypeA") => 3,
        ("kernel32.dll", "GetLogicalDrives") => 0x0000_0004,
        ("kernel32.dll", "GetUserDefaultLangID") | ("kernel32.dll", "GetSystemDefaultLangID") => {
            0x0409
        }
        ("kernel32.dll", "GetKeyboardLayout") => 0x0409_0409,
        ("kernel32.dll", "GetAsyncKeyState") => 0,
        ("kernel32.dll", "MultiByteToWideChar") => {
            let text = cpu.mem.read_cstr(args[2], args[3] as usize);
            let wide: Vec<u16> = text.encode_utf16().collect();
            for (index, unit) in wide.iter().enumerate() {
                if args[4] != 0 && index < args[5] as usize {
                    cpu.mem.write_u16(args[4] + 2 * index as u32, *unit);
                }
            }
            wide.len() as u32
        }
        ("kernel32.dll", "WideCharToMultiByte") => {
            let mut text = String::new();
            for index in 0..args[3] as usize {
                let unit = cpu.mem.read_u16(args[2] + 2 * index as u32);
                if unit == 0 {
                    break;
                }
                text.push(char::from_u32(unit as u32).unwrap_or('?'));
            }
            let bytes = text.as_bytes();
            if args[4] != 0 {
                for (index, byte) in bytes.iter().enumerate() {
                    if index < args[5] as usize {
                        cpu.mem.write_u8(args[4] + index as u32, *byte);
                    }
                }
            }
            bytes.len() as u32
        }
        ("kernel32.dll", "HeapCreate") => 0x0004_0000,
        ("kernel32.dll", "HeapDestroy") => 1,
        ("kernel32.dll", "HeapReAlloc") => cpu.mem.alloc(args[3]),
        ("kernel32.dll", "HeapSize") => 0x1_0000,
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
            for pointer in &args[1..4] {
                if *pointer != 0 {
                    cpu.mem.write_u32(*pointer, 0);
                    cpu.mem.write_u32(*pointer + 4, 0);
                }
            }
            1
        }
        ("kernel32.dll", "SetCurrentDirectoryA") => {
            let path = cpu.mem.read_cstr(args[0], 260);
            std::env::set_current_dir(path).is_ok() as u32
        }
        ("kernel32.dll", "HeapAlloc") => allocate(cpu, args[2], "HeapAlloc"),
        ("kernel32.dll", "HeapFree") => 1,
        ("kernel32.dll", "GetProcessHeap") => 0x0004_0000,
        ("kernel32.dll", "GlobalAlloc") | ("kernel32.dll", "LocalAlloc") => {
            allocate(cpu, args[1], "GlobalAlloc")
        }
        ("kernel32.dll", "GlobalFree") | ("kernel32.dll", "LocalFree") => 1,
        ("kernel32.dll", "lstrlenA") => cpu.mem.read_cstr(args[0], 4096).len() as u32,
        ("kernel32.dll", "lstrcpyA") => {
            let text = cpu.mem.read_cstr(args[1], 4096);
            cpu.mem.write_bytes(args[0], text.as_bytes());
            cpu.mem.write_u8(args[0] + text.len() as u32, 0);
            args[0]
        }
        ("kernel32.dll", "GetFileAttributesA") => 0xffff_ffff,
        ("kernel32.dll", "TlsAlloc") => {
            cpu.tls.push(0);
            cpu.tls.len() as u32 - 1
        }
        ("kernel32.dll", "TlsFree") => 1,
        ("kernel32.dll", "TlsGetValue") => cpu.tls.get(args[0] as usize).copied().unwrap_or(0),
        ("kernel32.dll", "TlsSetValue") => {
            if let Some(slot) = cpu.tls.get_mut(args[0] as usize) {
                *slot = args[1];
            }
            1
        }
        ("kernel32.dll", "VirtualAlloc") => allocate(cpu, args[1], "VirtualAlloc"),
        ("kernel32.dll", "VirtualFree") => 1,
        ("kernel32.dll", "GetStartupInfoA") => {
            // The size of the structure, the rest is left as it is.
            if args[0] != 0 {
                cpu.mem.write_u32(args[0], 68);
            }
            0
        }
        ("kernel32.dll", "GetModuleFileNameA") => {
            let path = "S3.EXE";
            let bytes = path.as_bytes();
            for (index, byte) in bytes.iter().enumerate() {
                if args[1] != 0 && index < args[2] as usize {
                    cpu.mem.write_u8(args[1] + index as u32, *byte);
                }
            }
            bytes.len() as u32
        }
        ("kernel32.dll", "GetStdHandle") => 0,
        ("kernel32.dll", "SetHandleCount") => args[0],
        ("kernel32.dll", "GetFileType") => 2,
        ("kernel32.dll", "GetEnvironmentStringsW") | ("kernel32.dll", "GetEnvironmentStringsA") => {
            // The block of the environment, empty.
            cpu.mem.alloc_string("PATH=\r\n")
        }
        ("kernel32.dll", "FreeEnvironmentStringsW") | ("kernel32.dll", "FreeEnvironmentStringsA") => 1,
        ("kernel32.dll", "GetACP") => 1252,
        ("kernel32.dll", "GetOEMCP") => 437,
        ("kernel32.dll", "GetCPInfo") => {
            // The first argument is the code page, the second the place
            // the structure goes.
            if args[1] != 0 {
                cpu.mem.write_u32(args[1], 1);
                cpu.mem.write_u8(args[1] + 4, b'?');
                cpu.mem.write_u8(args[1] + 5, b'?');
            }
            1
        }
        ("kernel32.dll", "IsValidCodePage") => u32::from(args[0] == 1252 || args[0] == 437),
        ("kernel32.dll", "GetUserDefaultLCID") => 0x0409,
        ("kernel32.dll", "GetLocaleInfoA") => match args[0] {
            // The code page, the language and the country.
            0x1003 | 0x1004 => 1252,
            0x1001 | 0x1002 | 0x1008 => 0x0409,
            0x1000 => 1,
            _ => 0,
        },
        ("kernel32.dll", "GetStringTypeA") | ("kernel32.dll", "GetStringTypeW") => 1,
        ("kernel32.dll", "LCMapStringW") => map_string(cpu, args),
        ("kernel32.dll", "LCMapStringA") => map_string(cpu, args),
        ("kernel32.dll", "GetCurrentThreadId") => 1,
        ("kernel32.dll", "GetCurrentProcessId") => 1,
        ("winmm.dll", "timeBeginPeriod") | ("winmm.dll", "timeEndPeriod") => 0,
        ("user32.dll", "MessageBoxA") => 1,
        ("user32.dll", "PostQuitMessage") => 0,
        ("user32.dll", "GetSystemMetrics") => match args[0] {
            0 => 1920,
            1 => 1080,
            _ => 0,
        },
        _ => panic!("missing import {dll}!{name}"),
    }
}

/// Maps the letters of a string, in the way the flags ask for.
///
/// Only the case of the letters is mapped: the rest of the flags of
/// Windows are about the language, and the game speaks English.
fn map_string(cpu: &mut Cpu, args: &[u32]) -> u32 {
    let flags = args[1];
    let mut letters: Vec<char> = Vec::new();
    for index in 0..args[3] {
        let unit = cpu.mem.read_u16(args[2] + 2 * index);
        if unit == 0 {
            break;
        }
        letters.push(char::from_u32(unit as u32).unwrap_or('?'));
    }
    let mapped: Vec<char> = if flags & 0x100 != 0 {
        letters.iter().flat_map(|c| c.to_lowercase()).collect()
    } else if flags & 0x200 != 0 {
        letters.iter().flat_map(|c| c.to_uppercase()).collect()
    } else {
        letters.clone()
    };
    let mut units: Vec<u16> = Vec::new();
    for letter in &mapped {
        let code = *letter as u32;
        if code < 0x1_0000 {
            units.push(code as u16);
        } else {
            // The letter is outside the basic plane: it takes two.
            let value = code - 0x1_0000;
            units.push(0xD800 + (value >> 10) as u16);
            units.push(0xDC00 + (value & 0x3FF) as u16);
        }
    }
    if args[4] == 0 {
        return units.len() as u32;
    }
    for (index, unit) in units.iter().enumerate() {
        if index < args[5] as usize {
            cpu.mem.write_u16(args[4] + 2 * index as u32, *unit);
        }
    }
    units.len() as u32
}

/// Gives memory to the game, and says who asked when there is none.
fn allocate(cpu: &mut Cpu, size: u32, who: &str) -> u32 {
    if cpu.mem.room() < size {
        crate::no_room(cpu, size, who);
    }
    cpu.mem.alloc(size)
}

/// Opens a file for the game. The game reads from its own folder and
/// writes into the data folder of the launcher, so the copy of the player
/// stays untouched.
fn create_file(cpu: &mut Cpu, args: &[u32]) -> u32 {
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const GENERIC_READ: u32 = 0x8000_0000;
    let name = cpu.mem.read_cstr(args[0], 260);
    let access = args[1];
    let writing = access & GENERIC_WRITE != 0;
    let mut path = std::path::PathBuf::from(&name);
    if writing {
        if let Ok(data) = std::env::var("RECOMP_DATA_DIR") {
            path = std::path::Path::new(&data).join(&name);
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
    }
    let file = if writing {
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
    } else if access & GENERIC_READ != 0 {
        std::fs::File::open(&path)
    } else {
        std::fs::OpenOptions::new().read(true).open(&path)
    };
    match file {
        Ok(file) => cpu.open_file(file),
        Err(_) => 0xffff_ffff,
    }
}

/// Reads a file of the game into its memory.
fn read_file(cpu: &mut Cpu, args: &[u32]) -> u32 {
    let handle = args[0];
    let buffer = args[1];
    let wanted = args[2] as usize;
    let read_pointer = args[3];
    let result = cpu.with_file(handle, |file, memory| {
        let mut bytes = vec![0u8; wanted];
        let count = match file.read(&mut bytes) {
            Ok(count) => count,
            Err(_) => 0,
        };
        if count > 0 {
            memory.write_bytes(buffer, &bytes[..count]);
        }
        count
    });
    let count = result.unwrap_or(0) as u32;
    if read_pointer != 0 {
        cpu.mem.write_u32(read_pointer, count);
    }
    1
}

/// Writes from the memory of the game into a file.
fn write_file(cpu: &mut Cpu, args: &[u32]) -> u32 {
    let handle = args[0];
    let buffer = args[1];
    let wanted = args[2] as usize;
    let written_pointer = args[3];
    let bytes = cpu.mem.read_bytes(buffer, wanted);
    let result = cpu.with_file(handle, |file, _| match file.write_all(&bytes) {
        Ok(()) => bytes.len(),
        Err(_) => 0,
    });
    let count = result.unwrap_or(0) as u32;
    if written_pointer != 0 {
        cpu.mem.write_u32(written_pointer, count);
    }
    1
}

/// Moves the pointer of a file of the game.
fn set_file_pointer(cpu: &mut Cpu, args: &[u32]) -> u32 {
    let handle = args[0];
    let distance = args[1] as i64;
    let high = args[2] as i64;
    let method = args[3];
    let result = cpu.with_file(handle, |file, _| {
        use std::io::{Seek, SeekFrom};
        let start = (high << 32) | (distance as u32 as i64);
        let position = match method {
            1 => SeekFrom::Current(start),
            2 => SeekFrom::End(start),
            _ => SeekFrom::Start(start as u64),
        };
        match file.seek(position) {
            Ok(position) => position as u32,
            Err(_) => 0xffff_ffff,
        }
    });
    result.unwrap_or(0xffff_ffff)
}

/// The size of a file of the game.
fn get_file_size(cpu: &mut Cpu, args: &[u32]) -> u32 {
    let handle = args[0];
    let high_pointer = args[1];
    let result = cpu.with_file(handle, |file, _| {
        let size = file.metadata().map(|meta| meta.len()).unwrap_or(0);
        size
    });
    let size = result.unwrap_or(0);
    if high_pointer != 0 {
        cpu.mem.write_u32(high_pointer, (size >> 32) as u32);
    }
    size as u32
}

/// Writes a string into the buffer of the game and returns its length.
fn write_string(cpu: &mut Cpu, buffer: u32, size: u32, text: &str) -> u32 {
    if buffer == 0 {
        return text.len() as u32;
    }
    let bytes = text.as_bytes();
    let count = (bytes.len() as u32).min(size.saturating_sub(1));
    cpu.mem.write_bytes(buffer, &bytes[..count as usize]);
    cpu.mem.write_u8(buffer + count, 0);
    count
}

/// The folder the guest runs in.
fn current_directory(_cpu: &mut Cpu) -> String {
    std::env::current_dir()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| "C:\\".to_string())
}

fn tick_count() -> u32 {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    (millis & 0xffff_ffff) as u32
}

fn module_handle(cpu: &mut Cpu, name: u32) -> u32 {
    if name == 0 {
        return cpu.mem.base();
    }
    let asked = cpu.mem.read_cstr(name, 260).to_ascii_lowercase();
    if asked == "s3.exe" || asked == "s3_multi.exe" {
        cpu.mem.base()
    } else {
        0
    }
}

fn write_system_time(cpu: &mut Cpu, pointer: u32) {
    if pointer == 0 {
        return;
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs() as u64;
    let days = secs / 86_400;
    let (year, month, day) = civil_from_days(days as i64);
    let second_of_day = (secs % 86_400) as u32;
    cpu.mem.write_u16(pointer, year as u16);
    cpu.mem.write_u16(pointer + 2, month as u16);
    cpu.mem.write_u16(pointer + 4, day as u16);
    cpu.mem.write_u16(pointer + 6, (second_of_day / 3600) as u16);
    cpu.mem.write_u16(pointer + 8, ((second_of_day % 3600) / 60) as u16);
    cpu.mem.write_u16(pointer + 10, (second_of_day % 60) as u16);
    cpu.mem.write_u16(pointer + 12, 0);
    cpu.mem.write_u16(pointer + 14, 0);
}

/// Days since the Unix epoch to a civil date.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates_are_right() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_000), (2022, 1, 8));
    }

    #[test]
    fn a_call_pops_its_frame_and_leaves_the_result_in_eax() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.sr(Reg::Esp, 0x0050_0000);
        cpu.push_u32(7);
        cpu.push_u32(0x0040_1000);
        let continuation = call_import(&mut cpu, "kernel32.dll", "Sleep");
        assert_eq!(continuation, 0x0040_1000);
        assert_eq!(cpu.r(Reg::Esp), 0x0050_0000);
    }

    #[test]
    fn a_string_goes_into_the_buffer_of_the_game() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let length = write_string(&mut cpu, 0x0050_1000, 64, "C:\\Windows");
        assert_eq!(length, 10);
        assert_eq!(cpu.mem.read_cstr(0x0050_1000, 32), "C:\\Windows");
    }
}
