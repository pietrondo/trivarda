//! The Win32 calls the game makes, served by the host.
//!
//! The game is a Win95 program. Its imports are answered here, so the
//! translated code talks to the real platform without an emulator.

use crate::{Cpu, Reg};
use std::time::{SystemTime, UNIX_EPOCH};

/// The imports the runtime answers today, with the number of arguments each
/// one takes. The launcher uses this list to tell what is still missing.
pub const SUPPORTED: &[(&str, &str, usize)] = &[
    ("kernel32.dll", "GetTickCount", 0),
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
    let result = dispatch(cpu, &dll.to_ascii_lowercase(), name, &args);
    cpu.sr(Reg::Eax, result);
    continuation
}

/// Runs one Win32 function with the arguments the caller gave.
pub fn dispatch(cpu: &mut Cpu, dll: &str, name: &str, args: &[u32]) -> u32 {
    match (dll, name) {
        ("kernel32.dll", "GetTickCount") => tick_count(),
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
        ("kernel32.dll", "HeapAlloc") => cpu.mem.alloc(args[2]),
        ("kernel32.dll", "HeapFree") => 1,
        ("kernel32.dll", "GetProcessHeap") => 0x0004_0000,
        ("kernel32.dll", "GlobalAlloc") | ("kernel32.dll", "LocalAlloc") => cpu.mem.alloc(args[1]),
        ("kernel32.dll", "GlobalFree") | ("kernel32.dll", "LocalFree") => 1,
        ("kernel32.dll", "lstrlenA") => cpu.mem.read_cstr(args[0], 4096).len() as u32,
        ("kernel32.dll", "lstrcpyA") => {
            let text = cpu.mem.read_cstr(args[1], 4096);
            cpu.mem.write_bytes(args[0], text.as_bytes());
            cpu.mem.write_u8(args[0] + text.len() as u32, 0);
            args[0]
        }
        ("kernel32.dll", "GetFileAttributesA") => 0xffff_ffff,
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
}
