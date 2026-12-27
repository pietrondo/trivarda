//! The calls of Windows the game makes.
//!
//! The game of 1998 is a program of Windows: it opens a window, asks the
//! system for the files, the fonts and the sound. Here every call it
//! makes has an answer: some of them do the real work, the others answer
//! what the game needs to go on.

use std::io::{Read, Write};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::window;
use crate::{Cpu, Reg};

/// The calls the runtime knows, with the number of arguments they take.
///
/// The number matters: the game counts on the system to take the
/// arguments off the stack, as the rules of the calling convention of
/// Windows say.
pub const SUPPORTED: &[(&str, &str, usize)] = &[
    // The files and the folders.
    ("kernel32.dll", "FindFirstFileA", 2),
    ("kernel32.dll", "FindNextFileA", 2),
    ("kernel32.dll", "FindClose", 1),
    ("kernel32.dll", "CreateDirectoryA", 2),
    ("kernel32.dll", "DeleteFileA", 1),
    ("kernel32.dll", "CopyFileA", 3),
    ("kernel32.dll", "MoveFileA", 2),
    ("kernel32.dll", "SetFileAttributesA", 2),
    ("kernel32.dll", "GetFileAttributesA", 1),
    ("kernel32.dll", "GetTempFileNameA", 4),
    ("kernel32.dll", "GetTempPathA", 2),
    ("kernel32.dll", "GetDiskFreeSpaceA", 4),
    ("kernel32.dll", "GetDriveTypeA", 1),
    ("kernel32.dll", "GetLogicalDrives", 0),
    ("kernel32.dll", "CreateFileA", 7),
    ("kernel32.dll", "ReadFile", 5),
    ("kernel32.dll", "WriteFile", 5),
    ("kernel32.dll", "CloseHandle", 1),
    ("kernel32.dll", "SetFilePointer", 4),
    ("kernel32.dll", "GetFileSize", 2),
    // The system of objects and the registry.
    ("ole32.dll", "CoCreateGuid", 1),
    ("ole32.dll", "CoInitialize", 1),
    ("ole32.dll", "CoInitializeEx", 2),
    ("ole32.dll", "CoUninitialize", 0),
    ("ole32.dll", "CoCreateInstance", 5),
    ("advapi32.dll", "RegOpenKeyExA", 5),
    ("advapi32.dll", "RegCreateKeyExA", 9),
    ("advapi32.dll", "RegSetValueExA", 6),
    ("advapi32.dll", "RegQueryValueExA", 6),
    ("advapi32.dll", "RegQueryInfoKeyA", 12),
    ("advapi32.dll", "RegEnumKeyExA", 8),
    ("advapi32.dll", "RegEnumValueA", 8),
    ("advapi32.dll", "RegDeleteKeyA", 2),
    ("advapi32.dll", "RegCloseKey", 1),
    ("advapi32.dll", "GetUserNameA", 2),
    ("shell32.dll", "ShellExecuteExA", 1),
    ("rpcrt4.dll", "UuidToStringA", 1),
    ("rpcrt4.dll", "RpcStringFreeA", 1),
    // The program itself.
    ("kernel32.dll", "GetCurrentProcess", 0),
    ("kernel32.dll", "GetCurrentThread", 0),
    ("kernel32.dll", "GetCurrentThreadId", 0),
    ("kernel32.dll", "GetCurrentProcessId", 0),
    ("kernel32.dll", "GetCommandLineA", 0),
    ("kernel32.dll", "GetModuleFileNameA", 3),
    ("kernel32.dll", "GetModuleHandleA", 1),
    ("kernel32.dll", "GetStartupInfoA", 1),
    ("kernel32.dll", "GetVersion", 0),
    ("kernel32.dll", "GetVersionExA", 1),
    ("kernel32.dll", "GetSystemInfo", 1),
    ("kernel32.dll", "GetSystemDirectoryA", 2),
    ("kernel32.dll", "GetWindowsDirectoryA", 2),
    ("kernel32.dll", "GetCurrentDirectoryA", 2),
    ("kernel32.dll", "SetCurrentDirectoryA", 1),
    ("kernel32.dll", "GetSystemTime", 1),
    ("kernel32.dll", "GetLocalTime", 1),
    ("kernel32.dll", "GetSystemTimeAsFileTime", 1),
    ("kernel32.dll", "GetTimeZoneInformation", 1),
    ("kernel32.dll", "FileTimeToSystemTime", 2),
    ("kernel32.dll", "FileTimeToLocalFileTime", 2),
    ("kernel32.dll", "FileTimeToDosDateTime", 3),
    ("kernel32.dll", "GetFileTime", 4),
    ("kernel32.dll", "GetTickCount", 0),
    ("kernel32.dll", "QueryPerformanceCounter", 1),
    ("kernel32.dll", "QueryPerformanceFrequency", 1),
    ("kernel32.dll", "Sleep", 1),
    ("kernel32.dll", "GetLastError", 0),
    ("kernel32.dll", "SetLastError", 1),
    ("kernel32.dll", "SetErrorMode", 1),
    ("kernel32.dll", "SetUnhandledExceptionFilter", 1),
    ("kernel32.dll", "UnhandledExceptionFilter", 1),
    ("kernel32.dll", "RtlUnwind", 4),
    ("kernel32.dll", "RaiseException", 4),
    ("kernel32.dll", "IsBadReadPtr", 2),
    ("kernel32.dll", "IsBadWritePtr", 2),
    ("kernel32.dll", "IsBadCodePtr", 1),
    ("kernel32.dll", "ExitProcess", 1),
    ("kernel32.dll", "TerminateProcess", 2),
    ("kernel32.dll", "ExitThread", 1),
    ("kernel32.dll", "CreateThread", 6),
    ("kernel32.dll", "ResumeThread", 1),
    ("kernel32.dll", "SetThreadPriority", 2),
    ("kernel32.dll", "OutputDebugStringA", 1),
    ("kernel32.dll", "GetEnvironmentStrings", 0),
    ("kernel32.dll", "GetEnvironmentStringsA", 0),
    ("kernel32.dll", "GetEnvironmentStringsW", 0),
    ("kernel32.dll", "FreeEnvironmentStringsA", 1),
    ("kernel32.dll", "FreeEnvironmentStringsW", 1),
    ("kernel32.dll", "SetEnvironmentVariableA", 2),
    ("kernel32.dll", "GlobalMemoryStatus", 1),
    // The memory.
    ("kernel32.dll", "HeapCreate", 3),
    ("kernel32.dll", "HeapDestroy", 1),
    ("kernel32.dll", "HeapAlloc", 3),
    ("kernel32.dll", "HeapFree", 3),
    ("kernel32.dll", "HeapReAlloc", 4),
    ("kernel32.dll", "HeapSize", 3),
    ("kernel32.dll", "GlobalAlloc", 2),
    ("kernel32.dll", "GlobalFree", 1),
    ("kernel32.dll", "LocalAlloc", 2),
    ("kernel32.dll", "LocalFree", 1),
    ("kernel32.dll", "VirtualAlloc", 4),
    ("kernel32.dll", "VirtualFree", 3),
    ("kernel32.dll", "VirtualProtect", 4),
    ("kernel32.dll", "VirtualQuery", 3),
    ("kernel32.dll", "MapViewOfFile", 5),
    ("kernel32.dll", "UnmapViewOfFile", 1),
    ("kernel32.dll", "CreateFileMappingA", 6),
    // The strings.
    ("kernel32.dll", "lstrlenA", 1),
    ("kernel32.dll", "lstrcpyA", 2),
    ("kernel32.dll", "MultiByteToWideChar", 6),
    ("kernel32.dll", "WideCharToMultiByte", 8),
    ("kernel32.dll", "GetACP", 0),
    ("kernel32.dll", "GetOEMCP", 0),
    ("kernel32.dll", "GetCPInfo", 2),
    ("kernel32.dll", "IsValidCodePage", 1),
    ("kernel32.dll", "IsValidLocale", 2),
    ("kernel32.dll", "GetUserDefaultLCID", 0),
    ("kernel32.dll", "GetUserDefaultLangID", 0),
    ("kernel32.dll", "GetSystemDefaultLangID", 0),
    ("kernel32.dll", "GetLocaleInfoA", 4),
    ("kernel32.dll", "GetLocaleInfoW", 4),
    ("kernel32.dll", "GetStringTypeA", 5),
    // The game calls the wide one with the four arguments of the old
    // Windows, so the runtime has to take only those off the stack.
    ("kernel32.dll", "GetStringTypeW", 4),
    ("kernel32.dll", "LCMapStringA", 6),
    ("kernel32.dll", "LCMapStringW", 6),
    ("kernel32.dll", "CompareStringA", 6),
    ("kernel32.dll", "CompareStringW", 6),
    ("kernel32.dll", "EnumSystemLocalesA", 2),
    ("kernel32.dll", "FormatMessageA", 7),
    // The locks and the threads.
    ("kernel32.dll", "InitializeCriticalSection", 1),
    ("kernel32.dll", "EnterCriticalSection", 1),
    ("kernel32.dll", "LeaveCriticalSection", 1),
    ("kernel32.dll", "DeleteCriticalSection", 1),
    ("kernel32.dll", "CreateEventA", 4),
    ("kernel32.dll", "CreateMutexA", 3),
    ("kernel32.dll", "CreateSemaphoreA", 4),
    ("kernel32.dll", "SetEvent", 1),
    ("kernel32.dll", "ResetEvent", 1),
    ("kernel32.dll", "PulseEvent", 1),
    ("kernel32.dll", "ReleaseSemaphore", 3),
    ("kernel32.dll", "ReleaseMutex", 1),
    ("kernel32.dll", "WaitForSingleObject", 2),
    ("kernel32.dll", "WaitForMultipleObjects", 4),
    ("kernel32.dll", "InterlockedExchange", 2),
    ("kernel32.dll", "InterlockedIncrement", 1),
    ("kernel32.dll", "InterlockedDecrement", 1),
    ("kernel32.dll", "TlsAlloc", 0),
    ("kernel32.dll", "TlsFree", 1),
    ("kernel32.dll", "TlsGetValue", 1),
    ("kernel32.dll", "TlsSetValue", 2),
    // The libraries.
    ("kernel32.dll", "LoadLibraryA", 1),
    ("kernel32.dll", "FreeLibrary", 1),
    ("kernel32.dll", "GetProcAddress", 2),
    // The processes.
    ("kernel32.dll", "CreateProcessA", 10),
    ("kernel32.dll", "GetExitCodeProcess", 2),
    ("kernel32.dll", "DuplicateHandle", 7),
    ("kernel32.dll", "GetStdHandle", 1),
    ("kernel32.dll", "SetStdHandle", 2),
    ("kernel32.dll", "SetHandleCount", 1),
    ("kernel32.dll", "GetFileType", 1),
    // The window of the game.
    ("user32.dll", "RegisterClassA", 1),
    ("user32.dll", "RegisterClassExA", 1),
    ("user32.dll", "CreateWindowExA", 12),
    ("user32.dll", "DestroyWindow", 1),
    ("user32.dll", "ShowWindow", 2),
    ("user32.dll", "ShowCursor", 1),
    ("user32.dll", "SetCursor", 1),
    ("user32.dll", "LoadCursorA", 2),
    ("user32.dll", "LoadIconA", 2),
    ("user32.dll", "GetCursorPos", 1),
    ("user32.dll", "GetMessagePos", 0),
    ("user32.dll", "ClientToScreen", 2),
    ("user32.dll", "ClipCursor", 1),
    ("user32.dll", "GetDC", 1),
    ("user32.dll", "ReleaseDC", 2),
    ("user32.dll", "BeginPaint", 2),
    ("user32.dll", "EndPaint", 2),
    ("user32.dll", "PeekMessageA", 5),
    ("user32.dll", "GetMessageA", 4),
    ("user32.dll", "TranslateMessage", 1),
    ("user32.dll", "DispatchMessageA", 1),
    ("user32.dll", "DefWindowProcA", 4),
    ("user32.dll", "PostMessageA", 4),
    ("user32.dll", "SendMessageA", 4),
    ("user32.dll", "SendMessageTimeoutA", 7),
    ("user32.dll", "PostThreadMessageA", 4),
    ("user32.dll", "PostQuitMessage", 1),
    ("user32.dll", "MsgWaitForMultipleObjects", 5),
    ("user32.dll", "SetWindowLongA", 3),
    ("user32.dll", "GetWindowLongA", 2),
    ("user32.dll", "GetClientRect", 2),
    ("user32.dll", "MoveWindow", 6),
    ("user32.dll", "GetSystemMetrics", 1),
    ("user32.dll", "SetRect", 5),
    ("user32.dll", "IsRectEmpty", 1),
    ("user32.dll", "PtInRect", 3),
    ("user32.dll", "IntersectRect", 3),
    ("user32.dll", "DrawTextA", 5),
    ("user32.dll", "wsprintfA", 2),
    ("user32.dll", "wvsprintfA", 3),
    ("user32.dll", "MessageBoxA", 4),
    // The drawing of the window.
    ("gdi32.dll", "LineTo", 3),
    ("gdi32.dll", "MoveToEx", 4),
    ("gdi32.dll", "SelectObject", 2),
    ("gdi32.dll", "DeleteObject", 1),
    ("gdi32.dll", "GetCurrentObject", 2),
    ("gdi32.dll", "GetStockObject", 1),
    ("gdi32.dll", "CreatePen", 3),
    ("gdi32.dll", "CreateFontIndirectA", 1),
    ("gdi32.dll", "CreateFontA", 14),
    ("gdi32.dll", "GetTextMetricsA", 2),
    ("gdi32.dll", "GetTextExtentPoint32A", 4),
    ("gdi32.dll", "GetTextExtentExPointA", 7),
    ("gdi32.dll", "TextOutA", 5),
    ("gdi32.dll", "SetBkMode", 2),
    ("gdi32.dll", "SetBkColor", 2),
    ("gdi32.dll", "SetTextColor", 2),
    ("gdi32.dll", "GetDeviceCaps", 2),
    ("gdi32.dll", "CreateRectRgn", 4),
    ("gdi32.dll", "SelectClipRgn", 2),
    ("gdi32.dll", "CreateCompatibleDC", 1),
    ("gdi32.dll", "DeleteDC", 1),
    ("gdi32.dll", "CreateDIBSection", 6),
    ("gdi32.dll", "GdiFlush", 0),
    // The sound and the music.
    ("_inmm.dll", "timeGetTime", 0),
    ("_inmm.dll", "timeBeginPeriod", 1),
    ("_inmm.dll", "timeEndPeriod", 1),
    ("_inmm.dll", "timeSetEvent", 5),
    ("_inmm.dll", "timeKillEvent", 1),
    ("_inmm.dll", "mciSendCommandA", 4),
    ("_inmm.dll", "mciSendStringA", 4),
    ("_inmm.dll", "mciGetErrorStringA", 3),
];

/// The calls that only have to answer a fixed thing.
///
/// The game asks for them and goes on: the answer is what the system
/// would answer when the thing it wants is not there.
const ANSWERS: &[(&str, &str, u32)] = &[
    ("kernel32.dll", "SetFileAttributesA", 1),
    ("kernel32.dll", "FindClose", 1),
    ("kernel32.dll", "GetTempFileNameA", 1),
    ("kernel32.dll", "GetCurrentProcess", 0xffff_ffff),
    ("kernel32.dll", "GetCurrentThread", 0xffff_fffe),
    ("kernel32.dll", "OutputDebugStringA", 0),
    ("kernel32.dll", "ResetEvent", 1),
    ("kernel32.dll", "SetEvent", 1),
    ("kernel32.dll", "PulseEvent", 1),
    ("kernel32.dll", "ReleaseSemaphore", 1),
    ("kernel32.dll", "ReleaseMutex", 1),
    ("kernel32.dll", "SetUnhandledExceptionFilter", 0),
    ("kernel32.dll", "UnhandledExceptionFilter", 0),
    ("kernel32.dll", "RtlUnwind", 0),
    ("kernel32.dll", "TerminateProcess", 1),
    ("kernel32.dll", "ExitThread", 0),
    ("kernel32.dll", "ResumeThread", 1),
    ("kernel32.dll", "SetThreadPriority", 1),
    ("kernel32.dll", "SetErrorMode", 0),
    ("kernel32.dll", "SetEnvironmentVariableA", 1),
    ("kernel32.dll", "FreeEnvironmentStringsA", 1),
    ("kernel32.dll", "FreeEnvironmentStringsW", 1),
    ("kernel32.dll", "EnumSystemLocalesA", 0),
    ("kernel32.dll", "IsValidLocale", 1),
    ("kernel32.dll", "IsBadReadPtr", 0),
    ("kernel32.dll", "IsBadWritePtr", 0),
    ("kernel32.dll", "IsBadCodePtr", 0),
    ("kernel32.dll", "SetEndOfFile", 1),
    ("kernel32.dll", "FlushFileBuffers", 1),
    ("kernel32.dll", "UnmapViewOfFile", 1),
    ("kernel32.dll", "SetStdHandle", 1),
    ("kernel32.dll", "GetExitCodeProcess", 1),
    ("kernel32.dll", "VirtualProtect", 1),
    ("kernel32.dll", "VirtualFree", 1),
    ("kernel32.dll", "GlobalFree", 1),
    ("kernel32.dll", "LocalFree", 1),
    ("kernel32.dll", "GetLogicalDrives", 0x0000_0004),
    ("kernel32.dll", "SetHandleCount", 1),
    ("ole32.dll", "CoInitialize", 0),
    ("ole32.dll", "CoInitializeEx", 0),
    ("ole32.dll", "CoUninitialize", 0),
    ("ole32.dll", "CoCreateInstance", 0),
    ("shell32.dll", "ShellExecuteExA", 1),
    ("rpcrt4.dll", "RpcStringFreeA", 0),
    ("kernel32.dll", "GetDriveTypeA", 3),
    ("user32.dll", "ShowWindow", 1),
    ("user32.dll", "DestroyWindow", 1),
    ("user32.dll", "ShowCursor", 1),
    ("user32.dll", "SetCursor", 1),
    ("user32.dll", "ClipCursor", 1),
    ("user32.dll", "ReleaseDC", 1),
    ("user32.dll", "EndPaint", 1),
    ("user32.dll", "TranslateMessage", 0),
    ("user32.dll", "DefWindowProcA", 0),
    ("user32.dll", "SetWindowLongA", 0),
    ("user32.dll", "GetWindowLongA", 0),
    ("user32.dll", "MoveWindow", 1),
    ("user32.dll", "IsRectEmpty", 0),
    ("user32.dll", "DrawTextA", 0),
    ("user32.dll", "wvsprintfA", 0),
    ("user32.dll", "MessageBoxA", 1),
    ("gdi32.dll", "LineTo", 1),
    ("gdi32.dll", "MoveToEx", 1),
    ("gdi32.dll", "DeleteObject", 1),
    ("gdi32.dll", "GetCurrentObject", 0),
    ("gdi32.dll", "SetBkMode", 1),
    ("gdi32.dll", "SetBkColor", 0),
    ("gdi32.dll", "SetTextColor", 0),
    ("gdi32.dll", "SelectClipRgn", 1),
    ("gdi32.dll", "DeleteDC", 1),
    ("gdi32.dll", "TextOutA", 1),
    // GDI operations are immediate, with no pending batch to flush.
    ("gdi32.dll", "GdiFlush", 1),
    ("_inmm.dll", "timeBeginPeriod", 0),
    ("_inmm.dll", "timeEndPeriod", 0),
    ("_inmm.dll", "timeKillEvent", 1),
    ("_inmm.dll", "mciSendCommandA", 0),
];

/// The imports of Windows that are `cdecl`: the caller takes their
/// arguments off the stack, so the callee must not.
const CDECL: &[(&str, &str)] = &[("user32.dll", "wsprintfA"), ("user32.dll", "wvsprintfA")];

/// Tells if an import leaves its arguments to the caller.
fn is_cdecl(dll: &str, name: &str) -> bool {
    CDECL.iter().any(|(known_dll, known_name)| {
        dll.eq_ignore_ascii_case(known_dll) && name.eq_ignore_ascii_case(known_name)
    })
}

/// The number of arguments an import takes, if the runtime knows it.
pub fn arg_count(dll: &str, name: &str) -> Option<usize> {
    let dll = dll.to_ascii_lowercase();
    SUPPORTED
        .iter()
        .find(|(known, known_name, _)| *known == dll && *known_name == name)
        .map(|(_, _, count)| *count)
}

/// How many calls of the system a thread makes in one turn of its own.
const SLICE: u32 = 256;

/// The class of DirectDraw, the one the game asks for.
const DIRECTDRAW_CLASS: [u8; 16] = [
    0xE0, 0x0E, 0xB7, 0xD7, 0x40, 0x43, 0xCF, 0x11, 0xB0, 0x63, 0x00, 0x20, 0xAF, 0xC2, 0xCD, 0x35,
];

/// The class of DirectPlay, the one the game asks for the multiplayer.
const DIRECTPLAY_CLASS: [u8; 16] = [
    0x20, 0x6D, 0xEB, 0xD1, 0x23, 0x89, 0xD0, 0x11, 0x9D, 0x97, 0x00, 0xA0, 0xC9, 0x0A, 0x43, 0xCB,
];

/// The class of the lobby of DirectPlay.
const DIRECTPLAYLOBBY_CLASS: [u8; 16] = [
    0x10, 0xF8, 0xE8, 0x2F, 0xA5, 0xB2, 0xD0, 0x11, 0xA7, 0x87, 0x00, 0x00, 0xF8, 0x03, 0xAB, 0xFC,
];

/// Calls one Win32 function the way the game does.
///
/// The guest stack holds the return address on top and the arguments
/// below it. The arguments are read there, the whole frame is popped and
/// the address the game continues at is returned. The result of the call
/// is left in EAX.
pub fn call_import(cpu: &mut Cpu, dll: &str, name: &str) -> u32 {
    crate::bench::tick(cpu);
    crate::bench::note_call(dll, name);
    crate::timers::ring(cpu);
    cpu.slice += 1;
    let count = arg_count(dll, name)
        .unwrap_or_else(|| panic!("missing import {dll}!{name}"));
    let mut args_buf = [0u32; 16];
    let mut args_heap;
    let args: &mut [u32] = if count <= args_buf.len() {
        &mut args_buf[..count]
    } else {
        args_heap = vec![0u32; count];
        &mut args_heap[..]
    };
    let stack = cpu.r(Reg::Esp);
    for (index, arg) in args.iter_mut().enumerate() {
        *arg = cpu.mem.read_u32(stack + 4 * (index as u32 + 1));
    }
    let continuation = cpu.pop_u32();
    // Most functions of Windows take their arguments off the stack; the
    // `cdecl` ones leave them to the caller.
    if !is_cdecl(dll, name) {
        for _ in 0..count {
            cpu.pop_u32();
        }
    }
    if trace_wanted(dll, name) {
        eprintln!(
            "import {dll}!{name} {args:?} at 0x{continuation:08X} t{}", cpu.thread_id
        );
        if name == "CreateEventA" || name == "CreateThread" {
            let words: Vec<String> = (0..24u32)
                .map(|index| format!("{:08X}", cpu.mem.read_u32(stack + 4 * index)))
                .collect();
            eprintln!("stack {name}: {}", words.join(" "));
        }
    }
    let result = dispatch(cpu, &dll.to_ascii_lowercase(), name, &args, stack);
    cpu.sr(Reg::Eax, result);
    if cpu.yielded {
        // The game gives control back: the frame it drew is whole, so the
        // picture of the screen is written now, once per frame.
        crate::ddraw::dump_picture_if_due(cpu);
        // The thread cannot go on: it stops after this call and the game
        // goes on with another thread.
        // shortcut: a wait inside a procedure called by the runtime (a
        // window procedure, an exception handler) resumes after the call
        // of the game that entered it, not inside it, when a message pump
        // or an input script makes that happen.
        cpu.slice = 0;
        cpu.resume_ip = continuation;
        cpu.redirect = Some(crate::threads::YIELD);
    } else if cpu.slice >= SLICE && cpu.held == 0 && cpu.redirect.is_none() {
        // The turn of the thread is over: it stops after this call and
        // goes on at its next turn, the way Windows takes the processor
        // from a thread that keeps calling the system and never waits.
        // A thread inside a critical section keeps its turn: the critical
        // sections are not held here, so another thread must not come in.
        // A thread the runtime called a procedure for keeps its turn too.
        cpu.slice = 0;
        cpu.yielded = true;
        cpu.resume_ip = continuation;
        cpu.redirect = Some(crate::threads::YIELD);
    }
    continuation
}

/// Tells if the pointer of the game is outside of its memory.
fn bad_pointer(cpu: &mut Cpu, addr: u32, len: u32) -> u32 {
    u32::from(!cpu.mem.is_readable(addr, len as usize))
}

/// Runs one Win32 function with the arguments the caller gave.

/// Runs one Win32 function with the arguments the caller gave.
pub fn dispatch(cpu: &mut Cpu, dll: &str, name: &str, args: &[u32], stack: u32) -> u32 {
    win32_kernel::dispatch_kernel(cpu, dll, name, args, stack)
}

#[path = "win32_kernel.rs"]
mod win32_kernel;
#[path = "win32_files.rs"]
mod win32_files;
#[path = "win32_process.rs"]
mod win32_process;
#[path = "win32_library.rs"]
mod win32_library;
#[path = "win32_user32.rs"]
mod win32_user32;
#[path = "win32_gdi32.rs"]
mod win32_gdi32;
#[path = "win32_ole32.rs"]
mod win32_ole32;
#[path = "win32_registry.rs"]
mod win32_registry;
#[path = "win32_misc.rs"]
mod win32_misc;
#[path = "win32_window.rs"]
mod win32_window;
#[path = "win32_locale.rs"]
mod win32_locale;
#[path = "win32_paths.rs"]
mod win32_paths;
#[path = "win32_find.rs"]
mod win32_find;
#[path = "win32_trace.rs"]
mod win32_trace;

use self::win32_files::*;
use self::win32_library::*;
use self::win32_window::*;
use self::win32_locale::*;
use self::win32_paths::*;
use self::win32_find::*;
use self::win32_trace::*;

pub(crate) use self::win32_trace::{tick_count, trace_enabled, trace_wanted};
pub(crate) use self::win32_window::write_message;

#[cfg(test)]
mod tests {
    use super::*;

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
    fn the_pointers_of_the_game_are_checked_the_way_windows_checks_them() {
        // The functions of the system take their arguments off the stack
        // themselves: the number of the arguments is the one of the real
        // function, or the stack of the game goes off by four bytes.
        assert_eq!(arg_count("kernel32.dll", "IsBadReadPtr"), Some(2));
        assert_eq!(arg_count("kernel32.dll", "IsBadWritePtr"), Some(2));
        assert_eq!(arg_count("kernel32.dll", "IsBadCodePtr"), Some(1));
    }


    #[test]
    fn a_pointer_outside_of_the_memory_of_the_game_is_a_bad_one() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        // The memory of the game is there.
        assert_eq!(bad_pointer(&mut cpu, 0x0040_1000, 4), 0);
        // The pointers that are not there are bad.
        assert_eq!(bad_pointer(&mut cpu, 0x0000_0000, 4), 1);
        assert_eq!(bad_pointer(&mut cpu, 0x0500_0000, 4), 1);
    }


    #[test]
    fn every_import_of_the_game_has_an_answer() {
        for (dll, name, _) in SUPPORTED {
            let count = arg_count(dll, name);
            assert!(count.is_some(), "{dll}!{name} has no count");
        }
    }


}
