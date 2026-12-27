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
pub fn dispatch(cpu: &mut Cpu, dll: &str, name: &str, args: &[u32], stack: u32) -> u32 {
    match (dll, name) {
        ("kernel32.dll", "GetTickCount") | ("_inmm.dll", "timeGetTime") => tick_count(),
        ("kernel32.dll", "GetVersion") => 0x0000_0a28,
        ("kernel32.dll", "GetModuleHandleA") => module_handle(cpu, args[0]),
        ("kernel32.dll", "GetCommandLineA") => {
            let path = guest_file_name(&cpu.game_path);
            cpu.mem.alloc_string(&path)
        }
        ("kernel32.dll", "ExitProcess") => {
            panic!("guest called ExitProcess({})", args[0]);
        }
        ("kernel32.dll", "Sleep") => {
            // The thread waits: another one takes its turn.
            cpu.yielded = true;
            cpu.waiting = Some(crate::threads::Wait::SleepUntil(
                Instant::now() + Duration::from_millis(args[0] as u64),
            ));
            0
        }
        ("kernel32.dll", "FormatMessageA") => format_system_message(cpu, args),
        ("kernel32.dll", "GetLastError") => cpu.last_error,
        ("kernel32.dll", "SetLastError") => {
            cpu.last_error = args[0];
            0
        }
        ("kernel32.dll", "InitializeCriticalSection") | ("kernel32.dll", "DeleteCriticalSection") => 0,
        ("kernel32.dll", "EnterCriticalSection") => {
            cpu.held += 1;
            0
        }
        ("kernel32.dll", "LeaveCriticalSection") => {
            cpu.held = cpu.held.saturating_sub(1);
            0
        }
        ("kernel32.dll", "GetSystemTime") | ("kernel32.dll", "GetLocalTime") => {
            write_system_time(cpu, args[0]);
            0
        }
        ("kernel32.dll", "GetSystemTimeAsFileTime") => {
            if args[0] != 0 {
                cpu.mem.write_u32(args[0], 0);
                cpu.mem.write_u32(args[0] + 4, 0);
            }
            0
        }
        ("kernel32.dll", "GetSystemDirectoryA") => write_string(cpu, args[0], args[1], "C:\\Windows\\System"),
        ("kernel32.dll", "GetWindowsDirectoryA") => write_string(cpu, args[0], args[1], "C:\\Windows"),
        ("kernel32.dll", "GetTempPathA") => {
            write_string(cpu, args[1], args[0], "C:\\Temp\\")
        }
        ("kernel32.dll", "GetTempFileNameA") => {
            write_string(cpu, args[0], args[1], "C:\\Temp\\s3.tmp");
            1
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
        ("kernel32.dll", "GetUserDefaultLangID") | ("kernel32.dll", "GetSystemDefaultLangID") => {
            0x0409
        }
        ("kernel32.dll", "GetKeyboardLayout") => 0x0409_0409,
        ("kernel32.dll", "GetAsyncKeyState") => 0,
        ("kernel32.dll", "lstrlenA") => {
            let mut length = 0u32;
            while cpu.mem.read_u8(args[0] + length) != 0 {
                length += 1;
            }
            length
        }
        ("kernel32.dll", "lstrcpyA") => {
            let mut index = 0u32;
            loop {
                let byte = cpu.mem.read_u8(args[1] + index);
                cpu.mem.write_u8(args[0] + index, byte);
                if byte == 0 {
                    break;
                }
                index += 1;
            }
            args[0]
        }
        ("kernel32.dll", "MultiByteToWideChar") => {
            let text = cpu.mem.read_cstr(args[2], args[3] as usize);
            let wide: Vec<u16> = text.encode_utf16().collect();
            for (index, unit) in wide.iter().enumerate() {
                if args[4] != 0 && index < args[5] as usize {
                    cpu.mem.write_u16(args[4] + 2 * index as u32, *unit);
                }
            }
            if args[4] != 0 && wide.len() < args[5] as usize {
                cpu.mem.write_u16(args[4] + 2 * wide.len() as u32, 0);
            }
            wide.len() as u32
        }
        ("kernel32.dll", "WideCharToMultiByte") => {
            let mut text = String::new();
            for index in 0..args[3] as u32 {
                let unit = cpu.mem.read_u16(args[2] + 2 * index);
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
                // The text ends with a zero, or the game reads what comes
                // after it.
                if bytes.len() < args[5] as usize {
                    cpu.mem.write_u8(args[4] + bytes.len() as u32, 0);
                }
            }
            bytes.len() as u32
        }
        ("kernel32.dll", "HeapCreate") => 0x0004_0000,
        ("kernel32.dll", "HeapDestroy") => 1,
        ("kernel32.dll", "HeapReAlloc") => {
            // The block grows: a new one is made and the content of the
            // old one is copied into it.
            let size = args[3];
            let old = args[2];
            let new = allocate(cpu, size, "HeapReAlloc");
            if let Some(old_size) = cpu.mem.size_of(old) {
                let content = cpu.mem.read_bytes(old, old_size.min(size) as usize);
                cpu.mem.write_bytes(new, &content);
            }
            new
        }
        ("kernel32.dll", "HeapSize") => cpu.mem.size_of(args[2]).unwrap_or(0),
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
            let ft = cpu
                .with_file(args[0], |file, _| {
                    file.metadata().ok().map(|meta| meta_filetime(&meta)).unwrap_or(0)
                })
                .unwrap_or(0);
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
        ("kernel32.dll", "TlsAlloc") => {
            let slot = cpu.tls_slots;
            cpu.tls_slots += 1;
            if cpu.tls.len() <= slot as usize {
                cpu.tls.resize(slot as usize + 1, 0);
            }
            slot
        }
        ("kernel32.dll", "TlsFree") => 1,
        ("kernel32.dll", "TlsGetValue") => cpu.tls.get(args[0] as usize).copied().unwrap_or(0),
        ("kernel32.dll", "TlsSetValue") => {
            if cpu.tls.len() <= args[0] as usize {
                cpu.tls.resize(args[0] as usize + 1, 0);
            }
            cpu.tls[args[0] as usize] = args[1];
            1
        }
        ("kernel32.dll", "VirtualAlloc") => {
            // The game asks for a place in particular: it gets it when
            // the place is inside the memory of the guest.
            let address = args[0];
            if address != 0
                && address >= cpu.mem.base()
                && address + args[1] <= cpu.mem.base() + cpu.mem.size() as u32
            {
                cpu.mem.set_size(address, args[1]);
                address
            } else {
                // Windows gives the memory of VirtualAlloc on a page, and
                // the game counts the pages of its own pool with it.
                allocate_aligned(cpu, args[1], "VirtualAlloc", 0x1000)
            }
        }
        ("kernel32.dll", "VirtualQuery") => {
            if args[0] != 0 {
                cpu.mem.write_u32(args[0], args[0]);
                cpu.mem.write_u32(args[0] + 4, args[0]);
                cpu.mem.write_u32(args[0] + 8, 0x1000);
                cpu.mem.write_u32(args[0] + 12, 0x1000);
                cpu.mem.write_u32(args[0] + 16, 0x1000);
                cpu.mem.write_u32(args[0] + 20, 0x40);
                cpu.mem.write_u32(args[0] + 24, 0x100000);
            }
            28
        }
        ("kernel32.dll", "MapViewOfFile") => map_view_of_file(cpu, args),
        ("kernel32.dll", "CreateFileMappingA") => {
            // The mapping remembers the file it comes from.
            cpu.mappings.push(args[0]);
            0x0000_A000 + cpu.mappings.len() as u32 - 1
        }
        ("kernel32.dll", "GetStartupInfoA") => {
            // The size of the structure, the rest is left as it is.
            if args[0] != 0 {
                cpu.mem.write_u32(args[0], 68);
            }
            0
        }
        ("kernel32.dll", "GetModuleFileNameA") => {
            // The game wants the whole path of the program, to find the
            // folder its data is in.
            let path = guest_file_name(&cpu.game_path);
            write_string(cpu, args[1], args[2], &path)
        }
        ("kernel32.dll", "GetStdHandle") => 0,
        ("kernel32.dll", "GetFileType") => 2,
        ("kernel32.dll", "GetVersionExA") => {
            // The version of Windows the game believes it is running on.
            if args[0] != 0 {
                cpu.mem.write_u32(args[0], 148);
                cpu.mem.write_u32(args[0] + 4, 5);
                cpu.mem.write_u32(args[0] + 8, 1);
                cpu.mem.write_u32(args[0] + 12, 2600);
                cpu.mem.write_u32(args[0] + 16, 2);
                cpu.mem.write_u32(args[0] + 20, 2);
            }
            1
        }
        ("kernel32.dll", "GetSystemInfo") => {
            if args[0] != 0 {
                cpu.mem.write_u16(args[0], 4);
                cpu.mem.write_u16(args[0] + 2, 0);
                cpu.mem.write_u32(args[0] + 4, 0x0000_1000);
                cpu.mem.write_u32(args[0] + 8, 0x1000);
                cpu.mem.write_u32(args[0] + 12, 0x1000);
                cpu.mem.write_u32(args[0] + 16, 1);
                cpu.mem.write_u32(args[0] + 20, 1);
            }
            0
        }
        ("kernel32.dll", "GlobalMemoryStatus") => {
            if args[0] != 0 {
                cpu.mem.write_u32(args[0], 0x1000);
                cpu.mem.write_u32(args[0] + 4, 0x8000_0000);
                cpu.mem.write_u32(args[0] + 8, 0x8000_0000);
                cpu.mem.write_u32(args[0] + 12, 0x1000);
                cpu.mem.write_u32(args[0] + 16, 0x4000_0000);
                cpu.mem.write_u32(args[0] + 20, 0x0800_0000);
                cpu.mem.write_u32(args[0] + 24, 0x0800_0000);
                cpu.mem.write_u32(args[0] + 28, 0);
            }
            0
        }
        ("kernel32.dll", "GetEnvironmentStringsW") => environment_block(cpu, true),
        ("kernel32.dll", "GetEnvironmentStringsA") | ("kernel32.dll", "GetEnvironmentStrings") => {
            environment_block(cpu, false)
        }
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
        ("kernel32.dll", "GetLocaleInfoA") => locale_info(cpu, args, false),
        ("kernel32.dll", "GetLocaleInfoW") => locale_info(cpu, args, true),
        ("kernel32.dll", "GetStringTypeA") => string_type_a(cpu, args),
        ("kernel32.dll", "GetStringTypeW") => string_type_w(cpu, args),
        ("kernel32.dll", "LCMapStringW") => map_string(cpu, args),
        ("kernel32.dll", "LCMapStringA") => map_string(cpu, args),
        ("kernel32.dll", "CompareStringA") | ("kernel32.dll", "CompareStringW") => 2,
        ("kernel32.dll", "GetCurrentThreadId") => cpu.thread_id,
        ("kernel32.dll", "GetCurrentProcessId") => 1,
        ("kernel32.dll", "QueryPerformanceCounter") => {
            if args[0] != 0 {
                cpu.mem.write_u32(args[0], tick_count());
            }
            1
        }
        ("kernel32.dll", "QueryPerformanceFrequency") => 1000,
        ("kernel32.dll", "WaitForSingleObject") => wait_for_single(cpu, args[0], args[1]),
        ("kernel32.dll", "WaitForMultipleObjects") => wait_for_multiple(cpu, args),
        ("kernel32.dll", "InterlockedExchange") => {
            let old = cpu.mem.read_u32(args[0]);
            cpu.mem.write_u32(args[0], args[1]);
            old
        }
        ("kernel32.dll", "InterlockedIncrement") => {
            let value = cpu.mem.read_u32(args[0]).wrapping_add(1);
            cpu.mem.write_u32(args[0], value);
            value
        }
        ("kernel32.dll", "InterlockedDecrement") => {
            let value = cpu.mem.read_u32(args[0]).wrapping_sub(1);
            cpu.mem.write_u32(args[0], value);
            value
        }
        ("kernel32.dll", "CreateEventA") => cpu.threads.new_event(args[1] != 0, args[2] != 0),
        // The mutex belongs to the thread that asks for it, or to nobody
        // when the game does not ask for it.
        ("kernel32.dll", "CreateMutexA") => {
            let owner = if args[1] != 0 { cpu.thread_id } else { 0 };
            cpu.threads.new_mutex(owner)
        }
        // The semaphore starts with the places the game gives it, and
        // with the most it can have.
        ("kernel32.dll", "CreateSemaphoreA") => cpu.threads.new_semaphore(args[1], args[2]),
        ("kernel32.dll", "ReleaseSemaphore") => {
            match cpu.threads.release_semaphore(args[0], args[1]) {
                Some(previous) => {
                    if args[2] != 0 {
                        cpu.mem.write_u32(args[2], previous);
                    }
                    1
                }
                None => 0,
            }
        }
        ("kernel32.dll", "ReleaseMutex") => {
            u32::from(cpu.threads.release_mutex(args[0], cpu.thread_id))
        }
        ("kernel32.dll", "SetEvent") => {
            cpu.threads.set_event(args[0], true);
            1
        }
        ("kernel32.dll", "ResetEvent") => {
            cpu.threads.set_event(args[0], false);
            1
        }
        ("kernel32.dll", "ResumeThread") => cpu.threads.resume(args[0]),
        ("kernel32.dll", "ExitThread") => {
            cpu.yielded = true;
            cpu.waiting = Some(crate::threads::Wait::Exit);
            0
        }
        ("kernel32.dll", "DuplicateHandle") => {
            if args[6] != 0 {
                cpu.mem.write_u32(args[6], 0x0000_9001);
            }
            1
        }
        ("kernel32.dll", "CreateThread") => {
            crate::threads::create(cpu, args[2], args[3], args[4], args[5])
        }
        ("kernel32.dll", "CreateProcessA") => {
            // The program of the game starts another one: the answer is
            // a process that never ends.
            if args[9] != 0 {
                cpu.mem.write_u32(args[9], 0x0000_9003);
                cpu.mem.write_u32(args[9] + 4, 0x0000_9004);
                cpu.mem.write_u32(args[9] + 8, 1);
                cpu.mem.write_u32(args[9] + 12, 2);
            }
            1
        }
        ("kernel32.dll", "IsBadReadPtr") | ("kernel32.dll", "IsBadWritePtr") => {
            // The memory of the game is one block: the pointer is bad
            // only when it is outside of it.
            bad_pointer(cpu, args[0], args[1])
        }
        ("kernel32.dll", "IsBadCodePtr") => bad_pointer(cpu, args[0], 1),
        ("kernel32.dll", "RaiseException") => {
            // The game uses the exceptions of C++: they are given to the
            // handlers of the chain of the thread, until one of them
            // takes them.
            let count = (args[2] as usize).min(15);
            let mut arguments = Vec::new();
            if args[3] != 0 {
                for index in 0..count {
                    arguments.push(cpu.mem.read_u32(args[3] + 4 * index as u32));
                }
            }
            // The address of the instruction that raised the exception.
            let address = cpu.mem.read_u32(stack);
            crate::seh::raise(cpu, args[0], args[1], address, &arguments, stack);
            0
        }
        ("kernel32.dll", "RtlUnwind") => {
            // The stack of the game is unwound up to the frame it is
            // given: the handlers of the frames that are left do their
            // clean up. Argument 3 is the optional exception record;
            // the fourth argument is a return value, not a pointer
            // to dispatcher context.
            let caller = if cpu.mem.is_readable(stack, 4) {
                cpu.mem.read_u32(stack)
            } else {
                cpu.eip
            };
            crate::seh::unwind(cpu, args[0], args[2], caller);
            0
        }
        ("kernel32.dll", "GetTimeZoneInformation") => {
            if args[0] != 0 {
                cpu.mem.write_u32(args[0], 0);
                cpu.mem.write_u32(args[0] + 4, 0);
                cpu.mem.write_u32(args[0] + 8, 0);
            }
            0
        }
        // The libraries the game asks for.
        ("kernel32.dll", "LoadLibraryA") => load_library(cpu, args[0]),
        ("kernel32.dll", "FreeLibrary") => 1,
        ("kernel32.dll", "GetProcAddress") => {
            // The name the game asks for.
            let name = cpu.mem.read_cstr(args[1], 128);
            crate::symbol(&name).unwrap_or(0)
        }
        // The window of the game.
        ("user32.dll", "RegisterClassA") => register_class(cpu, args[0], false),
        ("user32.dll", "RegisterClassExA") => register_class(cpu, args[0], true),
        ("user32.dll", "CreateWindowExA") => create_window(cpu, args),
        ("user32.dll", "ShowWindow") => show_window(cpu, args[0], args[1]),
        ("user32.dll", "GetDC") => 0x0000_2000,
        ("user32.dll", "BeginPaint") => {
            // The place the game paints in.
            if args[1] != 0 {
                cpu.mem.write_u32(args[1], 0x0000_2000);
                cpu.mem.write_u32(args[1] + 4, 1);
                write_rect(cpu, args[1] + 8, 0, 0, 640, 480);
            }
            0x0000_2000
        }
        ("user32.dll", "PeekMessageA") => peek_message(cpu, args),
        ("user32.dll", "GetMessageA") => get_message(cpu, args),
        ("user32.dll", "DispatchMessageA") => dispatch_message(cpu, args[0]),
        ("user32.dll", "PostMessageA") => {
            cpu.window.push(window::Message {
                hwnd: args[0],
                message: args[1],
                wparam: args[2],
                lparam: args[3],
            });
            1
        }
        ("user32.dll", "PostThreadMessageA") => {
            // The first argument is the thread the message goes to, then
            // the message and its two details, as in PostMessageA.
            // shortcut: the message goes in the one queue of the game, the
            // one the main thread takes: it is the only thread that reads
            // messages so far, add a queue for every thread when one does.
            cpu.window.push(window::Message {
                hwnd: 0,
                message: args[1],
                wparam: args[2],
                lparam: args[3],
            });
            1
        }
        ("user32.dll", "PostQuitMessage") => {
            for hwnd in cpu.window.window_handles() {
                cpu.window.push(window::Message {
                    hwnd,
                    message: 0x0012,
                    wparam: args[0],
                    lparam: 0,
                });
            }
            0
        }
        ("user32.dll", "SendMessageA") => {
            let wndproc = cpu.window.wndproc(args[0]).unwrap_or(0);
            window::call_wndproc(cpu, wndproc, args[0], args[1], args[2], args[3])
        }
        ("user32.dll", "SendMessageTimeoutA") => {
            let wndproc = cpu.window.wndproc(args[0]).unwrap_or(0);
            window::call_wndproc(cpu, wndproc, args[0], args[1], args[2], args[3])
        }
        ("user32.dll", "GetWindowLongA") => cpu.window.get_long(args[0]),
        ("user32.dll", "SetWindowLongA") => cpu.window.set_long(args[0], args[2]),
        ("user32.dll", "MsgWaitForMultipleObjects") => {
            window::pump(cpu);
            wait_for_multiple_or_message(cpu, args, Some(args[4]))
        }
        ("user32.dll", "GetClientRect") => {
            if args[1] != 0 {
                write_rect(cpu, args[1], 0, 0, cpu.ddraw.width, cpu.ddraw.height);
            }
            1
        }
        ("user32.dll", "GetCursorPos") => {
            if args[0] != 0 {
                cpu.mem.write_u32(args[0], cpu.window.mouse_x as u32);
                cpu.mem.write_u32(args[0] + 4, cpu.window.mouse_y as u32);
            }
            1
        }
        ("user32.dll", "GetMessagePos") => {
            let x = cpu.window.mouse_x as u32;
            let y = cpu.window.mouse_y as u32;
            (y << 16) | (x & 0xffff)
        }
        ("user32.dll", "ClientToScreen") => {
            // The point is the second argument: the first is the window,
            // and it is not a place to read or write.
            // shortcut: the window sits at the corner of the screen, so
            // the point does not move, move it when a window can be moved
            1
        }
        ("user32.dll", "LoadCursorA") | ("user32.dll", "LoadIconA") => 0x0000_3000,
        ("user32.dll", "SetRect") => {
            if args[0] != 0 {
                write_rect(cpu, args[0], args[1], args[2], args[3], args[4]);
            }
            1
        }
        ("user32.dll", "PtInRect") => {
            let rect = args[0];
            // The point comes by value, the two words after the rectangle.
            let x = args[1] as i32;
            let y = args[2] as i32;
            let left = cpu.mem.read_u32(rect) as i32;
            let top = cpu.mem.read_u32(rect + 4) as i32;
            let right = cpu.mem.read_u32(rect + 8) as i32;
            let bottom = cpu.mem.read_u32(rect + 12) as i32;
            u32::from(x >= left && x < right && y >= top && y < bottom)
        }
        ("user32.dll", "IntersectRect") => {
            let result = args[0];
            let one = args[1];
            let two = args[2];
            let left = cpu.mem.read_u32(one).max(cpu.mem.read_u32(two));
            let top = cpu.mem.read_u32(one + 4).max(cpu.mem.read_u32(two + 4));
            let right = cpu.mem.read_u32(one + 8).min(cpu.mem.read_u32(two + 8));
            let bottom = cpu.mem.read_u32(one + 12).min(cpu.mem.read_u32(two + 12));
            if result != 0 {
                write_rect(cpu, result, left, top, right, bottom);
            }
            u32::from(right > left && bottom > top)
        }
        ("user32.dll", "wsprintfA") => {
            // The format of the text of the game: only the letters and
            // the numbers are used. The arguments of the format are
            // on the stack, one after the other, above the two the
            // function always takes.
            let format = cpu.mem.read_cstr(args[1], 256);
            let text = format_text(cpu, &format, stack + 12);
            write_string(cpu, args[0], 1024, &text)
        }
        ("user32.dll", "GetSystemMetrics") => match args[0] {
            0 => cpu.ddraw.width,
            1 => cpu.ddraw.height,
            2 => cpu.ddraw.width,
            3 => cpu.ddraw.height,
            _ => 0,
        },
        // The drawing of the window.
        ("gdi32.dll", "CreateCompatibleDC") => cpu.ddraw.memory_dc(),
        ("gdi32.dll", "CreateFontIndirectA") => {
            let spec = if args[0] != 0 && cpu.mem.is_readable(args[0], 60) {
                crate::font::Font::from_logfont(&cpu.mem.read_bytes(args[0], 60))
            } else {
                None
            }
            .unwrap_or_default();
            if trace_wanted("gdi32.dll", "CreateFontIndirectA") {
                eprintln!("font indirect {spec:?}");
            }
            cpu.ddraw.new_font(spec)
        }
        ("gdi32.dll", "CreateFontA") => {
            let face = if args[13] != 0 {
                let bytes = cstr_bytes(cpu, args[13], 32);
                crate::font::decode_ansi(&bytes)
            } else {
                String::new()
            };
            let spec = crate::font::Font {
                height: args[0] as i32,
                width: args[1] as i32,
                weight: args[4],
                italic: args[5] != 0,
                underline: args[6] != 0,
                strike_out: args[7] != 0,
                charset: args[8] as u8,
                quality: args[11] as u8,
                face: if face.trim().is_empty() {
                    "Arial".to_string()
                } else {
                    face
                },
            };
            if trace_wanted("gdi32.dll", "CreateFontA") {
                eprintln!("font create {spec:?}");
            }
            cpu.ddraw.new_font(spec)
        }
        ("gdi32.dll", "SelectObject") => {
            if let Some(dc) = cpu.ddraw.memory_dcs.get_mut(&args[0]) {
                if cpu.ddraw.dibs.contains_key(&args[1]) {
                    return dc.bitmap.replace(args[1]).unwrap_or(0x0000_4000);
                }
                if cpu.ddraw.fonts.contains_key(&args[1]) || args[1] == 0x0000_4000 {
                    let selected = if args[1] == 0x0000_4000 {
                        None
                    } else {
                        Some(args[1])
                    };
                    let previous = dc.font;
                    dc.font = selected;
                    return previous.unwrap_or(0x0000_4000);
                }
                return 0x0000_4000;
            }
            // A font selected into a surface or window device context.
            if cpu.ddraw.fonts.contains_key(&args[1]) || args[1] == 0x0000_4000 {
                let selected = if args[1] == 0x0000_4000 {
                    None
                } else {
                    Some(args[1])
                };
                let previous = cpu.ddraw.text_font;
                cpu.ddraw.text_font = selected;
                return previous.unwrap_or(0x0000_4000);
            }
            0x0000_4000
        }
        ("gdi32.dll", "DeleteDC") => {
            cpu.ddraw.memory_dcs.remove(&args[0]);
            1
        }
        ("gdi32.dll", "DeleteObject") => {
            cpu.ddraw.dibs.remove(&args[0]);
            cpu.ddraw.fonts.remove(&args[0]);
            1
        }
        ("gdi32.dll", "GetStockObject")
        | ("gdi32.dll", "CreatePen") | ("gdi32.dll", "CreateRectRgn") => 0x0000_4000,
        ("gdi32.dll", "GetCurrentObject") => {
            if args[1] == 6 {
                if let Some(dc) = cpu.ddraw.memory_dcs.get(&args[0]) {
                    dc.font.unwrap_or(0x0000_4000)
                } else {
                    cpu.ddraw.text_font.unwrap_or(0x0000_4000)
                }
            } else {
                0x0000_4000
            }
        }
        ("gdi32.dll", "GetDeviceCaps") => match args[1] {
            0 => cpu.ddraw.width,
            1 => cpu.ddraw.height,
            8 => cpu.ddraw.width,
            10 => cpu.ddraw.width,
            12 => cpu.ddraw.height,
            14 => cpu.ddraw.width,
            16 => cpu.ddraw.height,
            _ => 0,
        },
        ("gdi32.dll", "GetTextMetricsA") => {
            // The metrics of the selected font, the one the game lays out
            // and centres its text with.
            if args[1] != 0 {
                let font = font_for_dc(cpu, args[0]);
                let metrics = crate::font::metrics(&font);
                for byte in 0..56u32 {
                    cpu.mem.write_u8(args[1] + byte, 0);
                }
                let values = [
                    metrics.height,
                    metrics.ascent,
                    metrics.descent,
                    metrics.internal_leading,
                    metrics.external_leading,
                    metrics.ave_char_width,
                    metrics.max_char_width,
                    metrics.weight,
                    0,
                    96,
                    96,
                ];
                for (index, value) in values.into_iter().enumerate() {
                    cpu.mem.write_u32(args[1] + 4 * index as u32, value);
                }
                cpu.mem.write_u8(args[1] + 44, 32);
                cpu.mem.write_u8(args[1] + 45, 255);
                cpu.mem.write_u8(args[1] + 46, b'?');
                cpu.mem.write_u8(args[1] + 47, b' ');
                cpu.mem.write_u8(args[1] + 48, u8::from(metrics.italic));
                cpu.mem.write_u8(args[1] + 49, u8::from(metrics.underline));
                cpu.mem.write_u8(args[1] + 50, u8::from(metrics.strike_out));
                cpu.mem.write_u8(args[1] + 52, metrics.charset);
            }
            1
        }
        ("gdi32.dll", "GetTextExtentPoint32A") => {
            if args[3] != 0 {
                let count = (args[2] as i32).clamp(0, 1024) as usize;
                let text = if count > 0 && args[1] != 0 {
                    text_of(cpu.mem.read_bytes(args[1], count))
                } else {
                    String::new()
                };
                let font = font_for_dc(cpu, args[0]);
                let (width, height) = crate::font::extent(menu_label(&text), &font);
                cpu.mem.write_u32(args[3], width);
                cpu.mem.write_u32(args[3] + 4, height);
            }
            1
        }
        ("gdi32.dll", "GetTextExtentExPointA") => {
            // The HDC is not a string. The application supplies the byte
            // count and separate outputs for the fit, advances and size.
            let [_, text, count, limit, fit, advances, size] =
                [args[0], args[1], args[2], args[3], args[4], args[5], args[6]];
            let count = count as i32;
            if count < 0
                || !cpu.mem.is_readable(size, 8)
                || (count != 0 && !cpu.mem.is_readable(text, count as usize))
                || (fit != 0 && !cpu.mem.is_readable(fit, 4))
                || (advances != 0
                    && !(count as usize)
                        .checked_mul(4)
                        .is_some_and(|len| cpu.mem.is_readable(advances, len)))
            {
                return 0;
            }
            let limit = if fit == 0 {
                u32::MAX
            } else {
                (limit as i32).max(0) as u32
            };
            let font = font_for_dc(cpu, args[0]);
            let mut prefix = String::new();
            let mut width = 0u32;
            let mut fitted = 0;
            if count > 0 {
                for (index, byte) in cpu.mem.read_bytes(text, count as usize).into_iter().enumerate()
                {
                    prefix.push_str(&crate::font::decode_ansi(&[byte]));
                    width = crate::font::text_width(&prefix, &font);
                    if width <= limit {
                        fitted += 1;
                        if advances != 0 {
                            cpu.mem.write_u32(advances + 4 * index as u32, width);
                        }
                    }
                }
            }
            if fit != 0 {
                cpu.mem.write_u32(fit, fitted);
            }
            cpu.mem.write_u32(size, width);
            cpu.mem.write_u32(size + 4, crate::font::metrics(&font).height);
            1
        }
        ("gdi32.dll", "SetBkMode") => {
            if let Some(dc) = cpu.ddraw.memory_dcs.get_mut(&args[0]) {
                return std::mem::replace(&mut dc.bk_mode, args[1]);
            }
            std::mem::replace(&mut cpu.ddraw.bk_mode, args[1])
        }
        ("gdi32.dll", "SetBkColor") => {
            if let Some(dc) = cpu.ddraw.memory_dcs.get_mut(&args[0]) {
                return std::mem::replace(&mut dc.bk_colour, args[1]);
            }
            std::mem::replace(&mut cpu.ddraw.bk_colour, args[1])
        }
        ("gdi32.dll", "SetTextColor") => {
            if let Some(dc) = cpu.ddraw.memory_dcs.get_mut(&args[0]) {
                return std::mem::replace(&mut dc.colour, args[1]);
            }
            let previous = cpu.ddraw.text_color;
            cpu.ddraw.text_color = args[1];
            previous
        }
        ("gdi32.dll", "TextOutA") => {
            // The text of the game, with the length it gives.
            let length = args[4].min(1024) as usize;
            if args[3] != 0 && length > 0 {
                let text = text_of(cpu.mem.read_bytes(args[3], length));
                crate::ddraw::draw_text(cpu, args[1] as i32, args[2] as i32, menu_label(&text));
            }
            1
        }
        ("user32.dll", "DrawTextA") => {
            // The same picture, put in the rectangle the game gives.
            let length = args[2] as i32;
            if args[1] != 0 && args[3] != 0 && length != 0 {
                let bytes = if length < 0 {
                    cstr_bytes(cpu, args[1], 512)
                } else {
                    cpu.mem.read_bytes(args[1], length.min(1024) as usize)
                };
                let text = text_of(bytes);
                let rect = [
                    cpu.mem.read_u32(args[3]) as i32,
                    cpu.mem.read_u32(args[3] + 4) as i32,
                    cpu.mem.read_u32(args[3] + 8) as i32,
                    cpu.mem.read_u32(args[3] + 12) as i32,
                ];
                let flags = args[4];
                if cpu.ddraw.memory_dcs.contains_key(&args[0]) {
                    if let Some((height, updated)) =
                        crate::ddraw::draw_mono_text(cpu, args[0], rect, &text, flags)
                    {
                        if flags & crate::font::DT_CALCRECT != 0 {
                            write_rect(
                                cpu,
                                args[3],
                                updated[0] as u32,
                                updated[1] as u32,
                                updated[2] as u32,
                                updated[3] as u32,
                            );
                        }
                        return height;
                    }
                    crate::ddraw::draw_text(cpu, rect[0], rect[1], menu_label(&text));
                    return 0;
                }
                let (height, updated) =
                    crate::ddraw::draw_text_surface(cpu, rect, menu_label(&text), flags);
                if flags & crate::font::DT_CALCRECT != 0 {
                    write_rect(
                        cpu,
                        args[3],
                        updated[0] as u32,
                        updated[1] as u32,
                        updated[2] as u32,
                        updated[3] as u32,
                    );
                }
                return height;
            }
            0
        }
        ("gdi32.dll", "CreateDIBSection") => {
            let info = args[1];
            let out = args[3]; // ppvBits; args[4] is the optional mapping handle.
            if out == 0 || !cpu.mem.is_readable(out, 4) {
                cpu.last_error = 87;
                return 0;
            }
            if info == 0 || !cpu.mem.is_readable(info, 40) || args[4] != 0 {
                cpu.mem.write_u32(out, 0);
                cpu.last_error = 87;
                return 0;
            }
            let width = cpu.mem.read_u32(info + 4) as i32;
            let height = (cpu.mem.read_u32(info + 8) as i32).unsigned_abs();
            let bpp = u32::from(cpu.mem.read_u16(info + 14));
            let compression = cpu.mem.read_u32(info + 16);
            let size = (width > 0
                && height > 0
                && cpu.mem.read_u32(info) >= 40
                && cpu.mem.read_u16(info + 12) == 1
                && matches!(bpp, 1 | 4 | 8 | 16 | 24 | 32)
                && (compression == 0 || (compression == 3 && matches!(bpp, 16 | 32))))
            .then(|| (width as u32).checked_mul(bpp))
            .flatten()
            .and_then(|row| row.checked_add(31))
            .and_then(|row| ((row / 32) * 4).checked_mul(height));
            let Some(size) = size else {
                cpu.mem.write_u32(out, 0);
                cpu.last_error = 87;
                return 0;
            };
            if size > cpu.mem.room().saturating_sub(15) {
                cpu.mem.write_u32(out, 0);
                cpu.last_error = 8; // ERROR_NOT_ENOUGH_MEMORY
                return 0;
            }
            let bits = allocate(cpu, size, "CreateDIBSection");
            cpu.mem.write_u32(out, bits);
            let mono = (bpp == 1 && compression == 0 && args[2] == 0 && height != 0)
                .then(|| crate::ddraw::MonoDib {
                    width: width as u32,
                    height,
                    pitch: size / height,
                    top_down: (cpu.mem.read_u32(info + 8) as i32) < 0,
                });
            cpu.ddraw.dibs.insert(bits, mono);
            bits // The runtime uses the allocation address as its synthetic handle.
        }
        ("_inmm.dll", "timeSetEvent") => cpu.timers.set(args[0], args[2], args[3], args[4]),
        ("_inmm.dll", "timeKillEvent") => cpu.timers.kill(args[0]),
        // The system of objects and the registry.
        ("ole32.dll", "CoCreateInstance") => {
            // The game asks for DirectDraw, for DirectPlay and for the
            // lobby of DirectPlay: it gets the object of each one.
            let class = if args[0] != 0 {
                cpu.mem.read_bytes(args[0], 16)
            } else {
                Vec::new()
            };
            let object = if class == DIRECTDRAW_CLASS {
                Some(crate::ddraw::new_object(cpu))
            } else if class == DIRECTPLAY_CLASS {
                Some(crate::dplay::new_object(cpu))
            } else if class == DIRECTPLAYLOBBY_CLASS {
                Some(crate::dplay::new_lobby_object(cpu))
            } else {
                None
            };
            match object {
                Some(object) => {
                    if args[4] != 0 {
                        cpu.mem.write_u32(args[4], object);
                    }
                    0
                }
                // Nothing else is there: the game goes on without it.
                None => 0x8004_0154,
            }
        }
        ("ole32.dll", "CoCreateGuid") => {
            // A number that never repeats: the game only wants one.
            if args[0] != 0 {
                for byte in 0..16u32 {
                    cpu.mem.write_u8(args[0] + byte, (byte * 7 + 3) as u8);
                }
            }
            0
        }
        ("advapi32.dll", "GetUserNameA") => {
            let name = "player";
            if args[0] != 0 {
                let bytes = name.as_bytes();
                for (index, byte) in bytes.iter().enumerate() {
                    if index < args[1] as usize {
                        cpu.mem.write_u8(args[0] + index as u32, *byte);
                    }
                }
                cpu.mem.write_u8(args[0] + bytes.len() as u32, 0);
            }
            name.len() as u32
        }
        ("advapi32.dll", "RegOpenKeyExA") => {
            let subkey = registry_name(cpu, args[1]);
            trace_registry("open", &subkey);
            match cpu.registry.open(args[0], &subkey) {
                Ok(handle) => {
                    if args[4] != 0 {
                        cpu.mem.write_u32(args[4], handle);
                    }
                    0
                }
                Err(code) => {
                    cpu.last_error = code;
                    code
                }
            }
        }
        ("advapi32.dll", "RegCreateKeyExA") => {
            let subkey = registry_name(cpu, args[1]);
            trace_registry("create", &subkey);
            match cpu.registry.create(args[0], &subkey) {
                Ok((handle, existed)) => {
                    // The handle comes back through the eighth argument,
                    // the disposition through the ninth.
                    if args[7] != 0 {
                        cpu.mem.write_u32(args[7], handle);
                    }
                    if args[8] != 0 {
                        // 1 is a new key, 2 is one that was already there.
                        cpu.mem.write_u32(args[8], if existed { 2 } else { 1 });
                    }
                    0
                }
                Err(code) => {
                    cpu.last_error = code;
                    code
                }
            }
        }
        ("advapi32.dll", "RegQueryValueExA") => {
            let name = registry_name(cpu, args[1]);
            trace_registry("query", &name);
            match cpu.registry.query(args[0], &name) {
                Some(value) => {
                    if args[3] != 0 {
                        cpu.mem.write_u32(args[3], value.kind);
                    }
                    let size = value.data.len() as u32;
                    // lpcbData points to the size of the buffer: the size
                    // that is there is the room, and the size of the value
                    // is given back in its place.
                    let room = if args[4] != 0 && args[5] != 0 {
                        cpu.mem.read_u32(args[5])
                    } else {
                        0
                    };
                    if args[5] != 0 {
                        cpu.mem.write_u32(args[5], size);
                    }
                    if args[4] == 0 {
                        0
                    } else {
                        if room < size {
                            cpu.last_error = crate::registry::ERROR_MORE_DATA;
                            return crate::registry::ERROR_MORE_DATA;
                        }
                        cpu.mem.write_bytes(args[4], &value.data);
                        0
                    }
                }
                None => {
                    cpu.last_error = crate::registry::ERROR_FILE_NOT_FOUND;
                    crate::registry::ERROR_FILE_NOT_FOUND
                }
            }
        }
        ("advapi32.dll", "RegSetValueExA") => {
            let name = registry_name(cpu, args[1]);
            trace_registry("set", &name);
            let data = if args[4] != 0 {
                cpu.mem.read_bytes(args[4], args[5] as usize)
            } else {
                Vec::new()
            };
            cpu.registry.set_value(
                args[0],
                &name,
                crate::registry::Value {
                    kind: args[3],
                    data,
                },
            );
            0
        }
        ("advapi32.dll", "RegQueryInfoKeyA") => {
            let subkeys = cpu.registry.subkeys(args[0]);
            let values = cpu.registry.value_list(args[0]);
            let longest = |names: &[String]| {
                names
                    .iter()
                    .map(|name| name.len() as u32 + 1)
                    .max()
                    .unwrap_or(0)
            };
            if args[4] != 0 {
                cpu.mem.write_u32(args[4], subkeys.len() as u32);
            }
            if args[5] != 0 {
                cpu.mem.write_u32(args[5], longest(&subkeys));
            }
            if args[6] != 0 {
                cpu.mem.write_u32(args[6], longest(&subkeys));
            }
            if args[7] != 0 {
                cpu.mem.write_u32(args[7], values.len() as u32);
            }
            if args[8] != 0 {
                cpu.mem.write_u32(args[8], longest(&values.iter().map(|(name, _)| name.clone()).collect::<Vec<_>>()));
            }
            if args[9] != 0 {
                let longest_value = values
                    .iter()
                    .map(|(_, value)| value.data.len() as u32)
                    .max()
                    .unwrap_or(0);
                cpu.mem.write_u32(args[9], longest_value);
            }
            0
        }
        ("advapi32.dll", "RegEnumKeyExA") => {
            let subkeys = cpu.registry.subkeys(args[0]);
            let index = args[1] as usize;
            match subkeys.get(index) {
                Some(name) => {
                    let bytes = name.as_bytes();
                    if args[2] != 0 {
                        // lpcchName points to the size of the buffer.
                        let room = if args[3] != 0 {
                            cpu.mem.read_u32(args[3]) as usize
                        } else {
                            0
                        };
                        if room > 0 {
                            let count = bytes.len().min(room - 1);
                            cpu.mem.write_bytes(args[2], &bytes[..count]);
                            cpu.mem.write_u8(args[2] + count as u32, 0);
                        }
                        if args[3] != 0 {
                            cpu.mem.write_u32(args[3], bytes.len() as u32 + 1);
                        }
                    }
                    if args[7] != 0 {
                        // The time of the last change: the runtime has no
                        // clock for it.
                        cpu.mem.write_u32(args[7], 0);
                        cpu.mem.write_u32(args[7] + 4, 0);
                    }
                    0
                }
                None => crate::registry::ERROR_NO_MORE_ITEMS,
            }
        }
        ("advapi32.dll", "RegEnumValueA") => {
            let values = cpu.registry.value_list(args[0]);
            let index = args[1] as usize;
            match values.get(index) {
                Some((name, value)) => {
                    let bytes = name.as_bytes();
                    if args[2] != 0 {
                        // lpcchValueName points to the size of the buffer.
                        let room = if args[3] != 0 {
                            cpu.mem.read_u32(args[3]) as usize
                        } else {
                            0
                        };
                        if room > 0 {
                            let count = bytes.len().min(room - 1);
                            cpu.mem.write_bytes(args[2], &bytes[..count]);
                            cpu.mem.write_u8(args[2] + count as u32, 0);
                        }
                        if args[3] != 0 {
                            cpu.mem.write_u32(args[3], bytes.len() as u32 + 1);
                        }
                    }
                    if args[5] != 0 {
                        cpu.mem.write_u32(args[5], value.kind);
                    }
                    let size = value.data.len() as u32;
                    if args[6] != 0 {
                        let room = if args[7] != 0 {
                            cpu.mem.read_u32(args[7])
                        } else {
                            0
                        };
                        if room < size {
                            cpu.last_error = crate::registry::ERROR_MORE_DATA;
                            if args[7] != 0 {
                                cpu.mem.write_u32(args[7], size);
                            }
                            return crate::registry::ERROR_MORE_DATA;
                        }
                        cpu.mem.write_bytes(args[6], &value.data);
                    }
                    if args[7] != 0 {
                        cpu.mem.write_u32(args[7], size);
                    }
                    0
                }
                None => crate::registry::ERROR_NO_MORE_ITEMS,
            }
        }
        ("advapi32.dll", "RegDeleteKeyA") => {
            let subkey = registry_name(cpu, args[1]);
            if cpu.registry.delete(args[0], &subkey) {
                0
            } else {
                cpu.last_error = crate::registry::ERROR_FILE_NOT_FOUND;
                crate::registry::ERROR_FILE_NOT_FOUND
            }
        }
        ("advapi32.dll", "RegCloseKey") => {
            cpu.registry.close(args[0]);
            0
        }
        ("kernel32.dll", "OutputDebugStringA") => {
            // The game writes its own trace in the debug output: the bench
            // reads it.
            if trace_enabled() {
                let text = cpu.mem.read_cstr(args[0], 512);
                eprintln!("game {text}");
            }
            0
        }
        ("rpcrt4.dll", "UuidToStringA") => cpu.mem.alloc_string("{00000000-0000-0000-0000-000000000000}"),
        ("_inmm.dll", "mciGetErrorStringA") => {
            if args[1] != 0 {
                cpu.mem.write_u8(args[1], 0);
            }
            0
        }
        ("_inmm.dll", "mciSendStringA") => {
            let command = cpu.mem.read_cstr(args[0], 256);
            if crate::music::is_cd_audio(&command) {
                crate::music::send_string(cpu, &command, args[1], args[2])
            } else {
                // The movie is not played: a `play` with `notify` is over at
                // once, and the window of the game hears the end of it the
                // way MCI tells it when a movie is over.
                if args[3] != 0 && command.starts_with("play ") && command.contains("notify") {
                    cpu.window.push(window::Message {
                        hwnd: args[3],
                        message: 0x03B9, // MM_MCINOTIFY.
                        wparam: 1,       // MCI_NOTIFY_SUCCESSFUL.
                        lparam: 0,
                    });
                }
                0
            }
        }
        _ => match ANSWERS
            .iter()
            .find(|(known, known_name, _)| *known == dll && *known_name == name)
        {
            Some((_, _, value)) => *value,
            None => panic!("missing import {dll}!{name}"),
        },
    }
}

/// The letters of the game, one byte for each.
fn menu_label(text: &str) -> &str {
    static LANGUAGE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let language = LANGUAGE.get_or_init(|| std::env::var("TRIVARDA_GAME_LANGUAGE").unwrap_or_default());
    crate::font::menu_label(text, language)
}

fn text_of(bytes: Vec<u8>) -> String {
    crate::font::decode_ansi(&bytes)
}

/// The font selected into a memory device context, or the surface one.
fn font_for_dc(cpu: &Cpu, dc: u32) -> crate::font::Font {
    if let Some(memory) = cpu.ddraw.memory_dcs.get(&dc) {
        cpu.ddraw.font_of(memory.font)
    } else {
        cpu.ddraw.font_of(cpu.ddraw.text_font)
    }
}

/// The bytes of a string of the game up to its terminator.
fn cstr_bytes(cpu: &Cpu, pointer: u32, max: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    for index in 0..max {
        let byte = cpu.mem.read_u8(pointer + index as u32);
        if byte == 0 {
            break;
        }
        bytes.push(byte);
    }
    bytes
}

/// Writes a rectangle: left, top, right and bottom.
fn write_rect(cpu: &mut Cpu, pointer: u32, left: u32, top: u32, right: u32, bottom: u32) {
    if pointer == 0 {
        return;
    }
    cpu.mem.write_u32(pointer, left);
    cpu.mem.write_u32(pointer + 4, top);
    cpu.mem.write_u32(pointer + 8, right);
    cpu.mem.write_u32(pointer + 12, bottom);
}

/// Remembers the procedure of a class of window.
fn register_class(cpu: &mut Cpu, pointer: u32, extended: bool) -> u32 {
    if pointer == 0 {
        return 0;
    }
    // The two classes of window have their fields in another place.
    let (procedure, name) = if extended {
        (cpu.mem.read_u32(pointer + 8), cpu.mem.read_u32(pointer + 40))
    } else {
        (cpu.mem.read_u32(pointer + 4), cpu.mem.read_u32(pointer + 36))
    };
    // The name of the class is a pointer: the class of a window is found
    // by it when the game opens one.
    if name == 0 {
        return 0;
    }
    let name = cpu.mem.read_cstr(name, 64);
    cpu.window.register_class(name, procedure);
    1
}

/// Opens the window of the game.
fn create_window(cpu: &mut Cpu, args: &[u32]) -> u32 {
    let name = if args[1] > 0x100 {
        cpu.mem.read_cstr(args[1], 64)
    } else {
        String::new()
    };
    let handle = cpu.window.create_window(&name);
    // Windows tells the procedure of the window that the window was made,
    // before the game gets its number back: the procedure of this game
    // keeps its object with the window in those messages.
    let wndproc = cpu.window.wndproc(handle).unwrap_or(0);
    if wndproc != 0 {
        // Windows gives the procedure the description of the window being
        // made: the procedure of CDAUDIO reads its object out of it.
        // The description is a structure with its own fields, not the
        // arguments of the call in the order they came.
        let created = cpu.mem.alloc(60);
        let fields = [
            (0, args[11]),    // lpCreateParams
            (4, args[10]),    // hInstance
            (8, args[9]),     // hMenu
            (12, args[8]),    // hwndParent
            (16, args[7]),    // cy
            (20, args[6]),    // cx
            (24, args[5]),    // y
            (28, args[4]),    // x
            (32, args[1]),    // lpszClass
            (36, 0),          // hIcon
            (40, 0),          // hCursor
            (44, 0),          // hbrBackground
            (48, args[2]),    // lpszWindowName
            (52, args[3]),    // dwStyle
            (56, args[0]),    // dwExStyle
        ];
        for (offset, value) in fields {
            cpu.mem.write_u32(created + offset, value);
        }
        for message in [0x0081, 0x0001] {
            window::call_wndproc(cpu, wndproc, handle, message, 0, created);
        }
    }
    handle
}

/// Shows a window of the game: the messages of Windows, the ones a
/// window gets when it comes on the screen and takes the focus.
fn show_window(cpu: &mut Cpu, handle: u32, command: u32) -> u32 {
    if command == 0 {
        // SW_HIDE: the window goes away.
        return 0;
    }
    let wndproc = cpu.window.wndproc(handle).unwrap_or(0);
    if wndproc != 0 {
        for (message, wparam, lparam) in [
            (0x0018, 1, 0),           // WM_SHOWWINDOW
            (0x001C, 1, 0),           // WM_ACTIVATEAPP, the application is active
            (0x0086, 1, 0xFFFF_FFFF), // WM_NCACTIVATE, without repainting
            (0x0006, 1, 0),           // WM_ACTIVATE, the window is active
            (0x0007, 0, 0),           // WM_SETFOCUS
        ] {
            window::call_wndproc(cpu, wndproc, handle, message, wparam, lparam);
        }
    }
    0
}

/// Takes the message at the head of the queue, if there is one.
fn peek_message(cpu: &mut Cpu, args: &[u32]) -> u32 {
    window::pump(cpu);
    let Some(message) = cpu.window.peek() else {
        return 0;
    };
    write_message(cpu, args[0], message);
    if args[4] == 1 {
        // The game takes the message away.
        cpu.window.take();
    }
    1
}

/// Waits for a message of the game.
fn get_message(cpu: &mut Cpu, args: &[u32]) -> u32 {
    window::pump(cpu);
    if let Some(message) = cpu.window.take() {
        write_message(cpu, args[0], message);
        return if message.message == 0x0012 { 0 } else { 1 };
    }
    // No message is waiting: the thread stops here, and the next one goes
    // on until a message arrives.
    cpu.yielded = true;
    cpu.waiting = Some(crate::threads::Wait::Message { pointer: args[0] });
    0
}

/// Waits for one handle of the game: an event or the end of a thread.
fn wait_for_single(cpu: &mut Cpu, handle: u32, ms: u32) -> u32 {
    if cpu.threads.is_event(handle) {
        if cpu.threads.take(handle, cpu.thread_id) {
            return 0;
        }
        if ms == 0 {
            return 0x0000_0102;
        }
        let deadline =
            (ms != 0xffff_ffff).then(|| Instant::now() + Duration::from_millis(ms as u64));
        cpu.yielded = true;
        cpu.waiting = Some(crate::threads::Wait::Event { handle, deadline });
        0
    } else if cpu.threads.is_thread(handle) {
        if cpu.threads.thread_finished(handle) {
            return 0;
        }
        if ms == 0 {
            return 0x0000_0102;
        }
        // shortcut: the wait for the end of a thread has no time limit;
        // a thread that never ends keeps this one waiting for good.
        cpu.yielded = true;
        cpu.waiting = Some(crate::threads::Wait::Thread { handle });
        0
    } else {
        // A handle of Windows the game has not made through the runtime.
        0x0000_0102
    }
}

/// Waits for some handles of the game.
fn wait_for_multiple(cpu: &mut Cpu, args: &[u32]) -> u32 {
    wait_for_multiple_or_message(cpu, args, None)
}

/// The USER32 variant treats matching input as an extra waitable object.
/// It does not dequeue the message: the game retrieves it separately.
fn wait_for_multiple_or_message(cpu: &mut Cpu, args: &[u32], wake_mask: Option<u32>) -> u32 {
    let count = args[0] as usize;
    let all = args[2] != 0;
    let ms = args[3];
    let invalid = if wake_mask.is_some() { u32::MAX } else { 0x0000_0102 };
    let max = if wake_mask.is_some() { 63 } else { 64 };
    if count > max || (count == 0 && wake_mask.is_none()) {
        return invalid;
    }
    let mut handles = Vec::with_capacity(count);
    for index in 0..count {
        let handle = cpu.mem.read_u32(args[1] + 4 * index as u32);
        if !cpu.threads.is_event(handle) && !cpu.threads.is_thread(handle) {
            if wake_mask.is_some() {
                cpu.last_error = 6; // ERROR_INVALID_HANDLE.
            }
            return invalid;
        }
        handles.push(handle);
    }
    let thread = cpu.thread_id;
    if let Some(value) = crate::threads::ready_multiple(cpu, &handles, all, wake_mask, thread) {
        return value;
    }
    if ms == 0 {
        return 0x0000_0102;
    }
    let deadline = (ms != u32::MAX).then(|| Instant::now() + Duration::from_millis(ms as u64));
    cpu.yielded = true;
    cpu.waiting = Some(crate::threads::Wait::Multiple {
        handles,
        all,
        deadline,
        wake_mask,
    });
    0
}

/// Writes a message in the place the game gave.
pub(crate) fn write_message(cpu: &mut Cpu, pointer: u32, message: window::Message) {
    if pointer == 0 {
        return;
    }
    cpu.mem.write_u32(pointer, message.hwnd);
    cpu.mem.write_u32(pointer + 4, message.message);
    cpu.mem.write_u32(pointer + 8, message.wparam);
    cpu.mem.write_u32(pointer + 12, message.lparam);
    cpu.mem.write_u32(pointer + 16, tick_count());
    cpu.mem.write_u32(pointer + 20, cpu.window.mouse_x as u32);
    cpu.mem.write_u32(pointer + 24, cpu.window.mouse_y as u32);
}

/// Gives a message to the procedure of the window.
fn dispatch_message(cpu: &mut Cpu, pointer: u32) -> u32 {
    if pointer == 0 {
        return 0;
    }
    let hwnd = cpu.mem.read_u32(pointer);
    let message = cpu.mem.read_u32(pointer + 4);
    let wparam = cpu.mem.read_u32(pointer + 8);
    let lparam = cpu.mem.read_u32(pointer + 12);
    let wndproc = cpu.window.wndproc(hwnd).unwrap_or(0);
    window::call_wndproc(cpu, wndproc, hwnd, message, wparam, lparam)
}

/// The text the game asks for, with the letters of the arguments.
fn format_text(cpu: &mut Cpu, format: &str, mut arguments: u32) -> String {
    let mut out = String::new();
    let mut chars = format.chars().peekable();
    while let Some(letter) = chars.next() {
        if letter != '%' {
            out.push(letter);
            continue;
        }
        match chars.next() {
            Some('%') => out.push('%'),
            Some('s') => {
                let pointer = cpu.mem.read_u32(arguments);
                arguments += 4;
                out.push_str(&cpu.mem.read_cstr(pointer, 256));
            }
            Some('d') => {
                let value = cpu.mem.read_u32(arguments) as i32;
                arguments += 4;
                out.push_str(&value.to_string());
            }
            Some('x') => {
                let value = cpu.mem.read_u32(arguments);
                arguments += 4;
                out.push_str(&format!("{value:x}"));
            }
            _ => out.push('%'),
        }
    }
    out
}

/// The library the game asks for: every one of them is here.
fn load_library(cpu: &mut Cpu, _name: u32) -> u32 {
    0x7000_1000 + cpu.ddraw.surfaces.len() as u32
}

/// Maps the letters of a string, in the way the flags ask for.
///
/// Only the case of the letters is mapped: the rest of the flags of
/// Windows are about the language, and the game speaks English.
fn map_string(cpu: &mut Cpu, args: &[u32]) -> u32 {
    let flags = args[1];
    let mut letters: Vec<char> = Vec::new();
    for index in 0..args[3] as u32 {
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

/// The block of the environment, in the way the game reads it.
///
/// The wide one is wide: the game looks for the names of the variables
/// with the letters of the system.
fn environment_block(cpu: &mut Cpu, wide: bool) -> u32 {
    let text = "PATH=C:\\Windows";
    if wide {
        let mut units: Vec<u16> = text.encode_utf16().collect();
        units.push(0);
        units.push(0);
        let address = cpu.mem.alloc((units.len() * 2) as u32);
        for (index, unit) in units.iter().enumerate() {
            cpu.mem.write_u16(address + 2 * index as u32, *unit);
        }
        address
    } else {
        let mut bytes = text.as_bytes().to_vec();
        bytes.push(0);
        bytes.push(0);
        let address = cpu.mem.alloc(bytes.len() as u32);
        cpu.mem.write_bytes(address, &bytes);
        address
    }
}

/// The names of the days of the week, in English.
const DAY_NAMES: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

/// The names of the days of the week, short.
const DAY_NAMES_SHORT: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// The names of the months of the year, in English.
const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// The names of the months of the year, short.
const MONTH_NAMES_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// The information of the locale, written in the buffer of the caller.
///
/// The game asks for the code page and reads the number in the buffer,
/// so the answer has to be the text of the number and not the number.
fn locale_info(cpu: &mut Cpu, args: &[u32], wide: bool) -> u32 {
    // lcid, lpctype, lpLCData, cchData
    let text = match args[1] {
        0x0001 => "001",
        0x1003 | 0x1004 => "1252",
        0x1001 => "United States",
        0x1002 => "English",
        // The way the numbers are written.
        0x0c => ", ",
        0x0d => "1",
        0x0e => ".",
        0x0f => ",",
        0x10 => "3",
        0x11 => "2",
        0x12 => "0",
        0x13 => "0",
        // The money.
        0x14 => "$",
        0x15 => "$",
        0x16 => ".",
        0x17 => ",",
        0x18 => "3",
        0x19 => "2",
        0x1a => "2",
        0x1b => "0",
        0x1c => "1",
        // The dates and the times.
        0x1d => "/",
        0x1e => ":",
        0x1f => "M/d/yy",
        0x20 => "dddd, MMMM d, yyyy",
        0x21 => "1",
        0x22 => "1",
        0x23 => "1",
        0x24 => "2",
        0x25 => "0",
        0x26 => "0",
        0x27 => "0",
        0x28 => "AM",
        0x29 => "PM",
        _ => "",
    };
    let text = match args[1] {
        // The names of the days, one for each day of the week.
        0x2a..=0x30 => DAY_NAMES[(args[1] - 0x2a) as usize],
        0x31..=0x37 => DAY_NAMES_SHORT[(args[1] - 0x31) as usize],
        // The names of the months, one for each month of the year.
        0x38..=0x43 => MONTH_NAMES[(args[1] - 0x38) as usize],
        0x44..=0x4f => MONTH_NAMES_SHORT[(args[1] - 0x44) as usize],
        // The signs of the numbers.
        0x50 => "",
        0x51 => "-",
        0x52 => "1",
        0x53 => "0",
        0x54 => "1",
        0x55 => "0",
        0x56 => "1",
        0x57 => "0",
        0x59 => "en",
        0x5a => "United States",
        0x5b => "244",
        0x5c => "English (United States)",
        0x5d => "H'HH':mm:ss",
        0x5e => "0409:00000409",
        0x69 => "nan",
        0x6a => "inf",
        0x6b => "-inf",
        0x6c => "Latn",
        0x6e => "en-US",
        0x70 => "0",
        0x71 => "0",
        0x72 => "English (United States)",
        0x73 => "English (United States)",
        0x74 => "1",
        0x75 => "1",
        0x76 => "%",
        0x77 => "\u{2030}",
        0x78 => "MMMM d",
        0x79 => "h:mm tt",
        0x7a => "en-US",
        0x7b => "en-US",
        0x7c => "dddd, MMMM d, yyyy",
        0x7e => "AM",
        0x7f => "PM",
        _ => text,
    };
    if args[2] == 0 {
        return text.len() as u32;
    }
    if wide {
        let mut units: Vec<u16> = text.encode_utf16().collect();
        units.push(0);
        let count = units.len() as u32 - 1;
        for (index, unit) in units.iter().enumerate() {
            if index as u32 >= args[3] {
                break;
            }
            cpu.mem.write_u16(args[2] + 2 * index as u32, *unit);
        }
        count
    } else {
        write_string(cpu, args[2], args[3], text)
    }
}

/// The type of the narrow characters, for the table of the game.
fn string_type_a(cpu: &mut Cpu, args: &[u32]) -> u32 {
    // lcid, dwInfoType, lpSrcStr, cchSrc, lpCharType
    let count = args[3];
    let source = args[2];
    let table = args[4];
    if !inside(cpu, source, count) || !inside(cpu, table, count) {
        return 0;
    }
    for index in 0..count {
        let byte = cpu.mem.read_u8(source + index);
        cpu.mem.write_u8(table + index, char_type(byte as u32) as u8);
    }
    count
}

/// The type of the wide characters, for the table of the game.
fn string_type_w(cpu: &mut Cpu, args: &[u32]) -> u32 {
    // dwInfoType, lpSrcStr, cchSrc, lpCharType
    let count = args[2];
    let source = args[1];
    let table = args[3];
    if !inside(cpu, source, count * 2) || !inside(cpu, table, count * 2) {
        return 0;
    }
    for index in 0..count {
        let unit = cpu.mem.read_u16(source + 2 * index);
        cpu.mem.write_u16(table + 2 * index, char_type(unit as u32));
    }
    count
}

/// The type of a character, in the way Windows tells it.
fn char_type(code: u32) -> u16 {
    let mut kind = 0u16;
    if (0x41..=0x5A).contains(&code) {
        kind |= 0x0001 | 0x0100; // upper, letter
    }
    if (0x61..=0x7A).contains(&code) {
        kind |= 0x0002 | 0x0100; // lower, letter
    }
    if (0x30..=0x39).contains(&code) {
        kind |= 0x0004 | 0x0080; // digit, hexadecimal
    }
    if (0x41..=0x46).contains(&code) || (0x61..=0x66).contains(&code) {
        kind |= 0x0080; // hexadecimal
    }
    if code == 0x20 {
        kind |= 0x0008 | 0x0040; // space, blank
    }
    if code < 0x20 || code == 0x7F {
        kind |= 0x0020; // control
    } else if kind == 0 && (0x21..=0x7E).contains(&code) {
        kind |= 0x0010; // punctuation
    }
    kind
}

/// True when the block of the game holds the bytes we are asked to touch.
fn inside(cpu: &Cpu, address: u32, size: u32) -> bool {
    let start = cpu.mem.base();
    address >= start
        && address
            .checked_add(size)
            .map(|end| end <= start + cpu.mem.size() as u32)
            .unwrap_or(false)
}

/// Puts a file of the game in the memory of the guest, as a mapping.
fn map_view_of_file(cpu: &mut Cpu, args: &[u32]) -> u32 {
    let index = args[0].wrapping_sub(0x0000_A000) as usize;
    let handle = match cpu.mappings.get(index) {
        Some(handle) => *handle,
        None => return 0,
    };
    let data = cpu
        .with_file(handle, |file, _| {
            let mut data = Vec::new();
            let _ = file.read_to_end(&mut data);
            data
        })
        .unwrap_or_default();
    if data.is_empty() {
        return 0;
    }
    let address = allocate(cpu, data.len() as u32, "MapViewOfFile");
    cpu.mem.write_bytes(address, &data);
    address
}

/// Gives memory to the game, and says who asked when there is none.
fn allocate(cpu: &mut Cpu, size: u32, who: &str) -> u32 {
    if cpu.mem.room() < size {
        crate::no_room(cpu, size, who);
    }
    cpu.mem.alloc(size)
}

/// Gives memory to the game on the alignment asked for.
fn allocate_aligned(cpu: &mut Cpu, size: u32, who: &str, align: u32) -> u32 {
    if cpu.mem.room() < size + align {
        crate::no_room(cpu, size, who);
    }
    cpu.mem.alloc_aligned(size, align)
}

/// Opens a file for the game. The game reads from its own folder and
/// writes into the data folder of the launcher, so the copy of the player
/// stays untouched.
fn create_file(cpu: &mut Cpu, args: &[u32]) -> u32 {
    let name = guest_path(cpu, args[0]);
    let data = crate::data_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    let cwd = std::env::current_dir().unwrap_or_default();
    let root = game_root(cpu);
    create_file_with_roots(cpu, &name, args[1], args[4], &data, &cwd, &root)
}

fn create_file_with_roots(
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

/// Moves the pointer of a file of the game and returns the new low DWORD.
fn set_file_pointer(cpu: &mut Cpu, args: &[u32]) -> u32 {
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
fn get_file_size(cpu: &mut Cpu, args: &[u32]) -> u32 {
    let handle = args[0];
    let result = cpu.with_file(handle, |file, _| file.metadata().map(|data| data.len()).unwrap_or(0));
    result.unwrap_or(0) as u32
}

/// The system-message cases used by the guest's Windows error reporter.
fn format_system_message(cpu: &mut Cpu, args: &[u32]) -> u32 {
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

/// The first handle of a folder the game is looking at.
const FIND_BASE: u32 = 0x0000_1000;

/// The path of a file of the game, as Windows writes it.
///
/// The long path of Windows starts with a prefix of four letters that
/// the runtime does not need.
fn guest_path(cpu: &Cpu, pointer: u32) -> String {
    let path = cpu.mem.read_cstr(pointer, 512);
    path.strip_prefix("\\\\?\\").unwrap_or(&path).to_string()
}

/// The path of the program, in the words of the game.
///
/// The game cuts the path of the program at the last sign of Windows, to
/// find the folder of its data, so on Unix the path is written with the
/// signs of Windows.
fn guest_file_name(path: &str) -> String {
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
fn write_path(name: &str) -> std::path::PathBuf {
    let data = crate::data_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    let cwd = std::env::current_dir().unwrap_or_default();
    write_path_for(name, &data, &cwd)
}

fn overlay_path(cpu: &Cpu, name: &str) -> std::path::PathBuf {
    let data = crate::data_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    let cwd = std::env::current_dir().unwrap_or_default();
    overlay_path_for(name, &data, &cwd, &game_root(cpu))
}

fn overlay_path_for(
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

fn split_path_parts(path: &str) -> Vec<&str> {
    path.split(['\\', '/'])
        .filter(|part| !part.is_empty() && *part != ".")
        .collect()
}

fn is_absolute_guest_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    path.starts_with(['\\', '/'])
        || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
}

/// The folder of the copy of the game: the only place the game reads
/// from.
fn game_root(cpu: &Cpu) -> std::path::PathBuf {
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
fn host_path(name: &str, _root: &std::path::Path, _cwd: &std::path::Path) -> std::path::PathBuf {
    std::path::PathBuf::from(name)
}

#[cfg(unix)]
fn host_path(name: &str, root: &std::path::Path, cwd: &std::path::Path) -> std::path::PathBuf {
    host_path_unix(name, root, cwd)
}

/// The path of the machine, on Unix.
///
/// The game speaks Windows: its paths are counted from the folder of the
/// copy. The paths of the machine (the ones that begin with a slash) are
/// the paths they are.
#[cfg(any(unix, test))]
fn host_path_unix(name: &str, root: &std::path::Path, cwd: &std::path::Path) -> std::path::PathBuf {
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
fn game_parts(name: &str, root: &std::path::Path, cwd: &std::path::Path) -> Vec<String> {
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
fn find_ignore_case(folder: &std::path::Path, name: &str) -> Option<std::path::PathBuf> {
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
fn resolve_case(base: &std::path::Path, parts: &[String]) -> std::path::PathBuf {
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

fn write_path_for(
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
    for (index, part) in relative.iter().enumerate() {
        // Align S3.EXE's `Save\` folder with recomplauncher.json's `{data}/saves`.
        if index == 0 && part.eq_ignore_ascii_case("save") {
            out.push("saves");
        } else {
            out.push(part);
        }
    }
    out
}

const FILETIME_UNIX_EPOCH_TICKS: u64 = 116_444_736_000_000_000;

fn meta_filetime(meta: &std::fs::Metadata) -> u64 {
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

fn filetime_to_systemtime(ft: u64) -> [u16; 8] {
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

/// Moves a file of the game into the data folder of the launcher.
///
/// The game moves the files of the CD to the disk: they are copied,
/// and the copy of the player stays where it is.
fn move_file(cpu: &mut Cpu, args: &[u32]) -> u32 {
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
fn source_of(path: &std::path::Path) -> Option<std::path::PathBuf> {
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
fn same_name(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .map(|c| match c {
            '-' | '_' | ' ' => '_',
            other => other,
        })
        .collect()
}

/// Copies a file of the game into the data folder of the launcher.
fn copy_file(cpu: &mut Cpu, args: &[u32]) -> u32 {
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
fn find_first_file(cpu: &mut Cpu, args: &[u32]) -> u32 {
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
fn find_next_file(cpu: &mut Cpu, args: &[u32]) -> u32 {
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
fn write_found(cpu: &mut Cpu, pointer: u32, entry: &crate::Found) {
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
fn list_folder(cpu: &Cpu, pattern: &str) -> Vec<crate::Found> {
    let data = crate::data_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    let cwd = std::env::current_dir().unwrap_or_default();
    list_folder_with_roots(pattern, &data, &cwd, &game_root(cpu))
}

fn list_folder_with_roots(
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
fn matches_mask(name: &str, mask: &str) -> bool {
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

/// Whether `RECOMP_TRACE` was set in the process environment.
#[inline]
pub(crate) fn trace_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("RECOMP_TRACE").is_some())
}

/// Cached `RECOMP_TRACE_ONLY` words (lowercased), or `None` to trace everything.
fn trace_only() -> Option<&'static [String]> {
    static ONLY: std::sync::OnceLock<Option<Vec<String>>> = std::sync::OnceLock::new();
    ONLY.get_or_init(|| {
        std::env::var("RECOMP_TRACE_ONLY").ok().map(|only| {
            only.split(',')
                .filter(|word| !word.is_empty())
                .map(|word| word.to_ascii_lowercase())
                .collect()
        })
    })
    .as_deref()
}

/// Says if a call of Windows goes in the trace of the imports.
///
/// RECOMP_TRACE turns the trace on. RECOMP_TRACE_ONLY keeps the calls
/// whose name holds one of its words, separated by commas: the trace of
/// a whole run is long enough to change the run.
pub(crate) fn trace_wanted(dll: &str, name: &str) -> bool {
    if !trace_enabled() {
        return false;
    }
    let Some(words) = trace_only() else {
        return true;
    };
    let full = format!("{dll}!{name}").to_ascii_lowercase();
    words.iter().any(|word| full.contains(word.as_str()))
}

/// Says which file the game asks for.
fn trace_file(what: &str, name: &str) {
    if trace_enabled() {
        eprintln!("file {what} {name}");
    }
}

/// Says which key or value the game asks for.
fn trace_registry(what: &str, name: &str) {
    if trace_enabled() {
        eprintln!("registry {what} {name}");
    }
}

/// The name of a key or of a value, as the game writes it.
fn registry_name(cpu: &Cpu, pointer: u32) -> String {
    if pointer == 0 {
        return String::new();
    }
    cpu.mem.read_cstr(pointer, 260)
}

/// The folder the guest runs in.
///
/// The game reasons with the signs of Windows, so the folder of the
/// guest is written with them.
fn current_directory(_cpu: &mut Cpu) -> String {
    let path = std::env::current_dir()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| "C:\\".to_string());
    if cfg!(unix) {
        path.replace('/', "\\")
    } else {
        path
    }
}

pub(crate) fn tick_count() -> u32 {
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
        return cpu.mem.base();
    }
    // Windows has loaded the libraries the game imports: the handle of
    // one of them is never zero. The name without an extension is the
    // library with the extension of Windows.
    loaded_library(&asked).unwrap_or(0)
}

/// The base of a library that the game imports, if Windows has it.
///
/// The handle is only a name: the game gives it to GetProcAddress,
/// that looks at the name of the function and not at the library.
fn loaded_library(asked: &str) -> Option<u32> {
    let asked = if asked.contains('.') {
        asked.to_string()
    } else {
        format!("{asked}.dll")
    };
    SUPPORTED
        .iter()
        .position(|entry| entry.0 == asked)
        .map(|index| 0x7000_2000 + index as u32)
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
    fn msg_wait_pops_all_five_arguments_and_prefers_a_ready_event() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.sr(Reg::Esp, cpu.mem.stack_top());
        cpu.push_u32(0x4321_ABCD);
        let guard = cpu.r(Reg::Esp);
        let handle = cpu.threads.new_event(false, true);
        let handles = cpu.mem.alloc(4);
        cpu.mem.write_u32(handles, handle);
        cpu.window.push(window::Message { hwnd: 0, message: 0x0204, wparam: 2, lparam: 0 });
        for value in [0x0004, u32::MAX, 0, handles, 1, 0x0040_1000] {
            cpu.push_u32(value);
        }

        assert_eq!(call_import(&mut cpu, "user32.dll", "MsgWaitForMultipleObjects"), 0x0040_1000);
        assert_eq!(cpu.r(Reg::Esp), guard);
        assert_eq!(cpu.mem.read_u32(guard), 0x4321_ABCD);
        assert_eq!(cpu.r(Reg::Eax), 0);
        assert!(!cpu.threads.ready(handle, cpu.thread_id));
        assert_eq!(cpu.window.waiting(), 1);
        assert_eq!(dispatch(&mut cpu, "user32.dll", "MsgWaitForMultipleObjects", &[1, handles, 0, u32::MAX, 0x0004], 0), 1);
        assert_eq!(cpu.window.waiting(), 1);
    }

    #[test]
    fn wsprintf_leaves_its_arguments_to_the_caller() {
        // wsprintfA is cdecl: the caller takes its arguments off the stack
        // with its own add esp, so the callee must not pop them.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.sr(Reg::Esp, cpu.mem.stack_top());
        cpu.push_u32(0x4321_ABCD);
        let guard = cpu.r(Reg::Esp);
        let format = cpu.mem.alloc_string("%d");
        let destination = cpu.mem.alloc(64);
        for value in [7u32, format, destination] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_1000);
        assert_eq!(call_import(&mut cpu, "USER32.dll", "wsprintfA"), 0x0040_1000);
        // Only the return address left the stack: the three arguments of
        // the caller are still there.
        assert_eq!(cpu.r(Reg::Esp), guard.wrapping_sub(12));
        assert_eq!(cpu.mem.read_u32(guard.wrapping_sub(12)), destination);
        assert_eq!(cpu.mem.read_cstr(destination, 8), "7");
    }

    #[test]
    fn mci_play_notify_tells_the_window_that_the_movie_is_over() {
        // The movie is not played: the end of the playback is the
        // MM_MCINOTIFY message to the window the command gave.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let play = cpu.mem.alloc_string("play test window notify");
        let args = [play, 0, 0, 0x0001_0000];
        assert_eq!(dispatch(&mut cpu, "_inmm.dll", "mciSendStringA", &args, 0x0050_0000), 0);
        let message = cpu.window.take().expect("message");
        assert_eq!(message.hwnd, 0x0001_0000);
        assert_eq!(message.message, 0x03B9);
        assert_eq!(message.wparam, 1);
        assert_eq!(message.lparam, 0);
        // The commands before it do not notify.
        let open = cpu.mem.alloc_string("open AVIVideo!01_00_00.dat alias test");
        let args = [open, 0, 0, 0x0001_0000];
        assert_eq!(dispatch(&mut cpu, "_inmm.dll", "mciSendStringA", &args, 0x0050_0000), 0);
        assert!(cpu.window.take().is_none());
    }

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
    fn the_memory_of_virtual_alloc_starts_on_a_page() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        // The heap of the guest moves off the page before.
        cpu.mem.alloc(24);
        let address = dispatch(
            &mut cpu,
            "kernel32.dll",
            "VirtualAlloc",
            &[0, 4096, 0x2000, 4],
            0x0050_0000,
        );
        assert_eq!(address & 0xFFF, 0);
    }

    #[test]
    fn the_region_of_the_memory_that_is_asked_for_is_a_page() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let asked = 0x0050_0000;
        let size = dispatch(
            &mut cpu,
            "kernel32.dll",
            "VirtualQuery",
            &[asked, 0, 0],
            0x0050_0000,
        );
        assert_eq!(size, 28);
        // Windows never gives a region that is not a whole number of
        // pages: the game counts the pages of the region it is given.
        assert_eq!(cpu.mem.read_u32(asked + 12) % 0x1000, 0);
    }

    #[test]
    fn the_handle_of_a_library_the_game_imports_is_never_zero() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        // The game asks for the library of COM without the extension.
        let ole32 = cpu.mem.alloc_string("ole32");
        assert_ne!(module_handle(&mut cpu, ole32), 0);
        // A library the game does not import is not loaded.
        let dinput = cpu.mem.alloc_string("dinput.dll");
        assert_eq!(module_handle(&mut cpu, dinput), 0);
    }

    #[test]
    fn the_masks_of_the_game_are_matched() {
        assert!(matches_mask("siedler3_00.dat", "*.dat"));
        assert!(matches_mask("S3.EXE", "*.EXE"));
        assert!(!matches_mask("siedler3_00.dat", "*.gfx"));
        assert!(matches_mask("abc", "a?c"));
        assert!(matches_mask("anything", "*"));
        assert!(!matches_mask("abc", "abc.d"));
    }

    /// The procedure of the window of the test.
    const WNDPROC: u32 = 0x0050_4000;

    /// What the procedure of the window saw: the window, the message and
    /// the two details.
    static SAW: std::sync::Mutex<Vec<(u32, u32, u32, u32)>> = std::sync::Mutex::new(Vec::new());

    /// Stands for the procedure of the window of the game.
    fn fake_wndproc(cpu: &mut Cpu, start: u32) -> u32 {
        if start != WNDPROC {
            return 0;
        }
        let stack = cpu.r(Reg::Esp);
        let seen = (
            cpu.mem.read_u32(stack + 4),
            cpu.mem.read_u32(stack + 8),
            cpu.mem.read_u32(stack + 12),
            cpu.mem.read_u32(stack + 16),
        );
        SAW.lock().unwrap().push(seen);
        cpu.sr(Reg::Eax, 1);
        0x7FFF_FF00
    }

    #[test]
    fn the_window_tells_its_procedure_that_it_was_made() {
        // Windows tells the procedure of a window that the window was made,
        // before the game gets its number: the procedure of this game is
        // where it keeps its object with the window.
        let _guard = crate::GUEST_RUN_LOCK.lock().unwrap();
        crate::set_guest_run(fake_wndproc);
        SAW.lock().unwrap().clear();
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.sr(Reg::Esp, 0x0050_0000);
        // The class of the test: its procedure and the pointer to its name.
        let class = cpu.mem.alloc_string("S3");
        let wndclass = cpu.mem.alloc(40);
        cpu.mem.write_u32(wndclass + 4, WNDPROC);
        cpu.mem.write_u32(wndclass + 36, class);
        assert_eq!(
            dispatch(&mut cpu, "user32.dll", "RegisterClassA", &[wndclass], 0x0050_0000),
            1
        );
        // The window of the test, of that class, with its own parameter.
        let name = cpu.mem.alloc_string("S3");
        let args = [0u32, name, 0, 0, 0, 0, 640, 480, 0, 0, 0, 0x0042_0000];
        let handle = dispatch(&mut cpu, "user32.dll", "CreateWindowExA", &args, 0x0050_0000);
        assert_ne!(handle, 0);
        assert_eq!(cpu.window.wndproc(handle), Some(WNDPROC));
        let saw = SAW.lock().unwrap().clone();
        assert_eq!(saw.len(), 2);
        assert_eq!((saw[0].0, saw[0].1), (handle, 0x0081));
        assert_eq!((saw[1].0, saw[1].1), (handle, 0x0001));
        // Both messages carry the description of the window: its parameter
        // is the one CreateWindowExA was given.
        let created = saw[0].3;
        assert_ne!(created, 0);
        assert_eq!(saw[1].3, created);
        assert_eq!(cpu.mem.read_u32(created), 0x0042_0000);
        assert_eq!(cpu.mem.read_u32(created + 20), 640);
    }

    #[test]
    fn the_window_tells_its_procedure_that_it_is_on_the_screen() {
        // Showing a window is not only a flag: Windows tells the procedure
        // that the window is on the screen and that it has the focus.
        let _guard = crate::GUEST_RUN_LOCK.lock().unwrap();
        crate::set_guest_run(fake_wndproc);
        SAW.lock().unwrap().clear();
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.sr(Reg::Esp, 0x0050_0000);
        let class = cpu.mem.alloc_string("S3");
        let wndclass = cpu.mem.alloc(40);
        cpu.mem.write_u32(wndclass + 4, WNDPROC);
        cpu.mem.write_u32(wndclass + 36, class);
        assert_eq!(
            dispatch(&mut cpu, "user32.dll", "RegisterClassA", &[wndclass], 0x0050_0000),
            1
        );
        let name = cpu.mem.alloc_string("S3");
        let args = [0u32, name, 0, 0, 0, 0, 640, 480, 0, 0, 0, 0];
        let handle = dispatch(&mut cpu, "user32.dll", "CreateWindowExA", &args, 0x0050_0000);
        SAW.lock().unwrap().clear();
        // SW_SHOW: the window comes on the screen.
        assert_eq!(
            dispatch(&mut cpu, "user32.dll", "ShowWindow", &[handle, 5], 0x0050_0000),
            0
        );
        let saw = SAW.lock().unwrap().clone();
        let seen: Vec<u32> = saw.iter().map(|(_, message, _, _)| *message).collect();
        assert_eq!(seen, vec![0x0018, 0x001C, 0x0086, 0x0006, 0x0007]);
        assert!(saw.iter().all(|(window, _, _, _)| *window == handle));
        // WM_ACTIVATEAPP: the application is active, the game turns its
        // drawing on.
        let active = saw.iter().find(|(_, message, _, _)| *message == 0x001C).unwrap();
        assert_eq!(active.2, 1);
    }

    #[test]
    fn the_metrics_of_a_font_are_written_where_the_game_asked() {
        // GetTextMetricsA(HDC, LPTEXTMETRICA): the first argument is the
        // device, the second is where the game reads the metrics.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let metrics = 0x0050_2000;
        let expected = crate::font::metrics(&crate::font::Font::default());
        assert_eq!(
            dispatch(
                &mut cpu,
                "gdi32.dll",
                "GetTextMetricsA",
                &[0x0001_0001, metrics],
                0x0050_0000
            ),
            1
        );
        assert_eq!(cpu.mem.read_u32(metrics), expected.height);
        assert_eq!(cpu.mem.read_u32(metrics + 4), expected.ascent);
        assert_eq!(cpu.mem.read_u32(metrics + 8), expected.descent);

        // A larger font the game asks for gives larger metrics.
        let logfont = cpu.mem.alloc(60);
        cpu.mem.write_u32(logfont, (-28_i32) as u32);
        cpu.mem.write_u32(logfont + 16, 700);
        let bytes = b"Arial\0";
        for (index, byte) in bytes.iter().enumerate() {
            cpu.mem.write_u8(logfont + 28 + index as u32, *byte);
        }
        let font = dispatch(&mut cpu, "gdi32.dll", "CreateFontIndirectA", &[logfont], 0);
        assert_ne!(font, 0);
        dispatch(&mut cpu, "gdi32.dll", "SelectObject", &[0x0001_0001, font], 0);
        dispatch(&mut cpu, "gdi32.dll", "GetTextMetricsA", &[0x0001_0001, metrics], 0);
        assert!(cpu.mem.read_u32(metrics) > expected.height);
    }

    #[test]
    fn the_extent_of_a_text_is_measured_on_the_text() {
        // GetTextExtentPoint32A(HDC, LPCSTR, int, LPSIZE): the text is the
        // second argument and the size the fourth.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let text = cpu.mem.alloc_string("Hello");
        let size = 0x0050_2100;
        assert_eq!(
            dispatch(
                &mut cpu,
                "gdi32.dll",
                "GetTextExtentPoint32A",
                &[0x0001_0001, text, 5, size],
                0x0050_0000
            ),
            1
        );
        let (width, height) = crate::font::extent("Hello", &crate::font::Font::default());
        assert_eq!(cpu.mem.read_u32(size), width);
        assert_eq!(cpu.mem.read_u32(size + 4), height);
    }

    #[test]
    fn text_extent_ex_uses_the_string_and_separate_output_buffers() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let text = cpu.mem.alloc_string("Wiide");
        let fit = 0x0050_2200;
        let dx = 0x0050_2300;
        let size = 0x0050_2400;
        let font = crate::font::Font::default();
        let limit = crate::font::text_width("Wi", &font);
        cpu.mem.write_u32(dx + 8, 999);
        assert_eq!(
            dispatch(
                &mut cpu,
                "gdi32.dll",
                "GetTextExtentExPointA",
                &[0x0001_0001, text, 3, limit, fit, dx, size],
                0x0050_0000,
            ),
            1
        );
        assert_eq!(cpu.mem.read_u32(fit), 2);
        assert_eq!(cpu.mem.read_u32(dx), crate::font::text_width("W", &font));
        assert_eq!(cpu.mem.read_u32(dx + 4), limit);
        assert_eq!(cpu.mem.read_u32(dx + 8), 999);
        assert_eq!(cpu.mem.read_u32(size), crate::font::text_width("Wii", &font));
        assert_eq!(cpu.mem.read_u32(size + 4), crate::font::metrics(&font).height);

        assert_eq!(
            dispatch(
                &mut cpu,
                "gdi32.dll",
                "GetTextExtentExPointA",
                &[0x0001_0001, text, 2, 0, 0, dx, size],
                0x0050_0000,
            ),
            1
        );
        assert_eq!(cpu.mem.read_u32(dx + 4), limit);
        assert_eq!(cpu.mem.read_u32(size), limit);
    }

    #[test]
    fn drawing_text_takes_the_five_arguments_of_windows() {
        // DrawTextA(HDC, LPCSTR, int, LPRECT, UINT): the game pushes five
        // words, and a sixth would leave its stack shifted.
        assert_eq!(arg_count("user32.dll", "DrawTextA"), Some(5));
    }

    #[test]
    fn a_point_of_the_window_is_already_a_point_of_the_screen() {
        // The call comes with the window first and the point second: the
        // point is the one the game wrote, and the window sits at the
        // corner of the screen, so the point stays where it is.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let point = 0x0050_1000;
        cpu.mem.write_u32(point, 400);
        cpu.mem.write_u32(point + 4, 300);
        let answer = dispatch(
            &mut cpu,
            "user32.dll",
            "ClientToScreen",
            &[0x0001_0000, point],
            0x0050_0000,
        );
        assert_eq!(answer, 1);
        assert_eq!(cpu.mem.read_u32(point), 400);
        assert_eq!(cpu.mem.read_u32(point + 4), 300);
    }

    #[test]
    fn the_size_of_a_block_is_the_one_that_was_asked() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let block = cpu.mem.alloc(320);
        let size = dispatch(
            &mut cpu,
            "kernel32.dll",
            "HeapSize",
            &[0x0004_0000, 0, block],
            0x0050_0000,
        );
        assert_eq!(size, 320);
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
    fn a_file_with_the_name_of_the_mission_is_found() {
        let dir = std::env::temp_dir().join("s3-name-test");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("448-2-island_3.map");
        std::fs::write(&file, b"x").unwrap();
        let asked = dir.join("448-2-Island 3.map");
        assert_eq!(source_of(&asked), Some(file.clone()));
        std::fs::remove_file(&file).unwrap();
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

    #[test]
    fn civil_dates_are_right() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_000), (2022, 1, 8));
    }

#[test]
    fn a_registry_value_gives_its_size_and_its_data() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.sr(Reg::Esp, 0x0050_0000);
        let subkey = cpu.mem.alloc_string("Software\\BlueByte\\Siedler3\\1.0\\General");
        let name = cpu.mem.alloc_string("Resolution");
        let handle_at = 0x0050_1000;
        let size_at = 0x0050_2000;
        let data_at = 0x0050_3000;
        let opened = dispatch(
            &mut cpu,
            "advapi32.dll",
            "RegOpenKeyExA",
            &[0x8000_0002, subkey, 0, 0, handle_at],
            0x0050_0000,
        );
        assert_eq!(opened, 0);
        let handle = cpu.mem.read_u32(handle_at);
        // The size of the value, with no buffer: the size comes back
        // in the pointer, and the pointer stays where it is.
        cpu.mem.write_u32(size_at, 0);
        let asked = dispatch(
            &mut cpu,
            "advapi32.dll",
            "RegQueryValueExA",
            &[handle, name, 0, 0, 0, size_at],
            0x0050_0000,
        );
        assert_eq!(asked, 0);
        assert_eq!(cpu.mem.read_u32(size_at), 4);
        // With a buffer of the right size, the data comes back too.
        cpu.mem.write_u32(size_at, 4);
        let read = dispatch(
            &mut cpu,
            "advapi32.dll",
            "RegQueryValueExA",
            &[handle, name, 0, 0, data_at, size_at],
            0x0050_0000,
        );
        assert_eq!(read, 0);
        assert_eq!(cpu.mem.read_u32(data_at), 0);
    }

    #[test]
    fn a_key_that_is_created_gives_its_handle_back() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.sr(Reg::Esp, 0x0050_0000);
        let subkey = cpu.mem.alloc_string("Software\\BlueByte\\Siedler3\\1.0\\Patches");
        let handle_at = 0x0050_1000;
        let disposition_at = 0x0050_2000;
        let security_at = 0x0050_3000;
        cpu.mem.write_u32(security_at, 0xAAAA_AAAA);
        let created = dispatch(
            &mut cpu,
            "advapi32.dll",
            "RegCreateKeyExA",
            &[
                0x8000_0002,
                subkey,
                0,
                0,
                0,
                0x0000_F003,
                security_at,
                handle_at,
                disposition_at,
            ],
            0x0050_0000,
        );
        assert_eq!(created, 0);
        // The handle comes back through the eighth argument, the
        // disposition through the ninth. The security attributes are
        // the seventh: the runtime has nothing to write there.
        let handle = cpu.mem.read_u32(handle_at);
        assert_ne!(handle, 0);
        assert_eq!(cpu.mem.read_u32(security_at), 0xAAAA_AAAA);
        assert_eq!(cpu.mem.read_u32(disposition_at), 2);
        // The key is there: the game can ask for the values of it.
        let name = cpu.mem.alloc_string("inpatch");
        let size_at = 0x0050_4000;
        let data_at = 0x0050_5000;
        cpu.mem.write_u32(size_at, 0);
        let asked = dispatch(
            &mut cpu,
            "advapi32.dll",
            "RegQueryValueExA",
            &[handle, name, 0, 0, 0, size_at],
            0x0050_0000,
        );
        assert_eq!(asked, 0);
        assert_eq!(cpu.mem.read_u32(size_at), 2);
        cpu.mem.write_u32(size_at, 2);
        let read = dispatch(
            &mut cpu,
            "advapi32.dll",
            "RegQueryValueExA",
            &[handle, name, 0, 0, data_at, size_at],
            0x0050_0000,
        );
        assert_eq!(read, 0);
        assert_eq!(cpu.mem.read_cstr(data_at, 8), "0");
    }

    #[test]
    fn a_string_is_copied_into_the_buffer_of_the_game() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let source = cpu.mem.alloc_string("Siedler 3");
        let destination = 0x0050_1000;
        let result = dispatch(
            &mut cpu,
            "kernel32.dll",
            "lstrcpyA",
            &[destination, source],
            0x0050_0000,
        );
        assert_eq!(result, destination);
        assert_eq!(cpu.mem.read_cstr(destination, 32), "Siedler 3");
        let length = dispatch(
            &mut cpu,
            "kernel32.dll",
            "lstrlenA",
            &[destination],
            0x0050_0000,
        );
        assert_eq!(length, 9);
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
    fn interlocked_exchange_leaves_the_callers_saved_word_on_the_stack() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let target = 0x0050_1000;
        cpu.mem.write_u32(target, 27);
        cpu.sr(Reg::Esp, 0x0050_0000);
        cpu.push_u32(0xA1B2_C3D4);
        let saved = cpu.r(Reg::Esp);
        cpu.push_u32(5);
        cpu.push_u32(target);
        cpu.push_u32(0x0040_1000);
        let continuation = call_import(&mut cpu, "KERNEL32.dll", "InterlockedExchange");
        assert_eq!(continuation, 0x0040_1000);
        assert_eq!(cpu.r(Reg::Eax), 27);
        assert_eq!(cpu.mem.read_u32(target), 5);
        assert_eq!(cpu.r(Reg::Esp), saved);
        assert_eq!(cpu.pop_u32(), 0xA1B2_C3D4);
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

    #[test]
    fn the_locale_tells_the_code_page_in_the_buffer() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let length = locale_info(&mut cpu, &[0x0409, 0x1004, 0x0050_1000, 8], false);
        assert_eq!(length, 4);
        assert_eq!(cpu.mem.read_cstr(0x0050_1000, 8), "1252");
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
    fn the_calls_of_gdi_take_the_arguments_of_windows() {
        // The prototypes of wingdi.h: the game pushes its arguments and
        // the runtime takes them off the stack, so a count of one more
        // moves the stack of the game by four bytes and the return of
        // the function of the game goes to a place that is not code.
        assert_eq!(arg_count("gdi32.dll", "CreatePen"), Some(3));
        assert_eq!(arg_count("gdi32.dll", "LineTo"), Some(3));
        assert_eq!(arg_count("gdi32.dll", "MoveToEx"), Some(4));
        assert_eq!(arg_count("gdi32.dll", "GetTextMetricsA"), Some(2));
        assert_eq!(arg_count("gdi32.dll", "GetTextExtentExPointA"), Some(7));
        assert_eq!(arg_count("gdi32.dll", "TextOutA"), Some(5));
        assert_eq!(arg_count("gdi32.dll", "CreateDIBSection"), Some(6));
    }

    #[test]
    fn the_point_of_p_in_rect_comes_by_value() {
        // PtInRect takes the rectangle and the two words of the point:
        // a pointer in place of the point would read the coordinate.
        assert_eq!(arg_count("user32.dll", "PtInRect"), Some(3));
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let rect = cpu.mem.alloc(16);
        dispatch(&mut cpu, "user32.dll", "SetRect", &[rect, 10, 20, 100, 200], 0);
        let inside = dispatch(&mut cpu, "user32.dll", "PtInRect", &[rect, 10, 20], 0);
        let outside = dispatch(&mut cpu, "user32.dll", "PtInRect", &[rect, 5, 20], 0);
        assert_eq!((inside, outside), (1, 0));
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
    fn the_locale_answers_the_names_of_the_days() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        // The second day of the week.
        assert_eq!(locale_info(&mut cpu, &[0x0409, 0x2b, 0, 0], false), 6);
        // The first month of the year.
        assert_eq!(locale_info(&mut cpu, &[0x0409, 0x38, 0, 0], false), 7);
        // The sign of the negative numbers.
        assert_eq!(locale_info(&mut cpu, &[0x0409, 0x51, 0, 0], false), 1);
    }

    #[test]
    fn the_locale_answers_the_separators_of_the_numbers() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        // The point of the decimals.
        assert_eq!(locale_info(&mut cpu, &[0x0409, 0x0e, 0, 0], false), 1);
        // The group of the thousands.
        assert_eq!(locale_info(&mut cpu, &[0x0409, 0x10, 0, 0], false), 1);
        // The sign of the money.
        assert_eq!(locale_info(&mut cpu, &[0x0409, 0x14, 0, 0], false), 1);
    }

    #[test]
    fn the_type_of_the_letters_goes_into_the_table_of_the_game() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.mem.write_u16(0x0050_1000, 'A' as u16);
        cpu.mem.write_u16(0x0050_1002, '7' as u16);
        let count = string_type_w(&mut cpu, &[1, 0x0050_1000, 2, 0x0050_2000]);
        assert_eq!(count, 2);
        assert_eq!(cpu.mem.read_u16(0x0050_2000) & 0x0003, 0x0001);
        assert_eq!(cpu.mem.read_u16(0x0050_2002) & 0x0004, 0x0004);
    }

    #[test]
    fn dib_section_writes_the_bitmap_pointer_to_the_fourth_argument() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let info = cpu.mem.alloc(48);
        let out = cpu.mem.alloc(4);
        cpu.mem.write_u32(info, 40);
        cpu.mem.write_u32(info + 4, 33);
        cpu.mem.write_u32(info + 8, (-3_i32) as u32);
        cpu.mem.write_u16(info + 12, 1);
        cpu.mem.write_u16(info + 14, 1);
        let original = cpu.mem.read_bytes(info, 48);
        let bitmap = dispatch(&mut cpu, "gdi32.dll", "CreateDIBSection", &[0, info, 0, out, 0, 0], 0);
        let bits = cpu.mem.read_u32(out);
        assert_ne!(bits, 0, "ppvBits must receive writable memory");
        assert_ne!(bitmap, 0);
        assert_eq!(cpu.mem.read_bytes(info, 48), original, "BITMAPINFO is read-only");
        // A 33-pixel monochrome row occupies 8 bytes after DWORD padding.
        assert_eq!(cpu.mem.size_of(bits), Some(24));
        cpu.mem.write_u8(bits + 23, 0x5a);
        assert_eq!(cpu.mem.read_u8(bits + 23), 0x5a);
    }

    #[test]
    fn tutorial_drawtext_writes_selected_top_down_monochrome_dib_and_reports_height() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let info = cpu.mem.alloc(48);
        let out = cpu.mem.alloc(4);
        let rect = cpu.mem.alloc(16);
        let text = cpu.mem.alloc_string("A A");
        cpu.mem.write_u32(info,40);
        cpu.mem.write_u32(info+4,33);
        cpu.mem.write_u32(info+8,(-40_i32) as u32);
        cpu.mem.write_u16(info+12,1);
        cpu.mem.write_u16(info+14,1);
        cpu.mem.write_u32(info+44,0x00ff_ffff);
        for (i,v) in [0,0,8,40].into_iter().enumerate() {
            cpu.mem.write_u32(rect+i as u32*4,v);
        }
        let bitmap=dispatch(&mut cpu,"gdi32.dll","CreateDIBSection",&[0,info,0,out,0,0],0);
        let bits=cpu.mem.read_u32(out);
        let dc=dispatch(&mut cpu,"gdi32.dll","CreateCompatibleDC",&[0],0);
        assert_ne!(bitmap,0);
        assert_ne!(dc,0);
        assert_ne!(dispatch(&mut cpu,"gdi32.dll","SelectObject",&[dc,bitmap],0),0);
        dispatch(&mut cpu,"gdi32.dll","SetTextColor",&[dc,0x00ff_ffff],0);
        let font = crate::font::Font::default();
        let layout = crate::font::layout_in_rect(
            "A A",
            &font,
            [0, 0, 8, 40],
            crate::font::DT_WORDBREAK,
        );
        assert_eq!(layout.lines.len(), 2);
        let height = dispatch(&mut cpu, "user32.dll", "DrawTextA", &[dc, text, 3, rect, 0x10], 0);
        assert_eq!(height, layout.lines_height, "height includes both wrapped lines");
        let mask = cpu.mem.read_bytes(bits, 320);
        let step = (crate::font::metrics(&font).height
            + crate::font::metrics(&font).external_leading)
            .max(1);
        let has_ink = |mut rows: std::ops::Range<u32>| {
            rows.any(|row| {
                let start = (row * 8) as usize;
                mask.get(start..start + 8)
                    .is_some_and(|line| line.iter().any(|b| *b != 0))
            })
        };
        assert!(has_ink(0..step));
        assert!(has_ink(step..step * 2));
        assert!(mask.chunks_exact(8).all(|line| line[1..].iter().all(|b| *b == 0)),
            "RECT clipping and row padding");
        assert!(mask.chunks_exact(8).all(|line| line[5..].iter().all(|b| *b == 0)),
            "DWORD row padding is untouched");
        assert_eq!(dispatch(&mut cpu, "gdi32.dll", "DeleteDC", &[dc], 0), 1);
        assert_eq!(cpu.mem.read_bytes(bits, 320), mask, "deleting DC must not delete selected bitmap");
    }

    #[test]
    fn drawtext_on_the_surface_wraps_and_clips_to_its_rectangle() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let width = 80u32;
        let height = 40u32;
        let frame = cpu.mem.alloc(width * height * 2);
        cpu.ddraw.surfaces.push(crate::ddraw::Surface {
            address: frame,
            width,
            height,
            bpp: 16,
            pitch: width * 2,
            primary: true,
            src_blt_key: None,
            dst_blt_key: None,
        });
        cpu.ddraw.dc_surface = Some(0);
        cpu.ddraw.text_color = 0x00FF_FFFF;
        let message = "one two three four five six seven eight nine ten";
        let text = cpu.mem.alloc_string(message);
        let rect = cpu.mem.alloc(16);
        for (index, value) in [10i32, 5, 60, 35].into_iter().enumerate() {
            cpu.mem.write_u32(rect + index as u32 * 4, value as u32);
        }
        let flags = crate::font::DT_WORDBREAK | crate::font::DT_CENTER;
        let drawn = dispatch(
            &mut cpu,
            "user32.dll",
            "DrawTextA",
            &[0x0001_0001, text, message.len() as u32, rect, flags],
            0,
        );
        assert!(drawn > 0);
        let mut inside = false;
        for y in 0..height {
            for x in 0..width {
                let pixel = cpu.mem.read_u16(frame + (y * width + x) * 2);
                let inside_rect = x >= 10 && x < 60 && y >= 5 && y < 35;
                if pixel != 0 {
                    assert!(inside_rect, "ink outside the rectangle at {x},{y}");
                    inside = true;
                }
            }
        }
        assert!(inside, "the text drew no pixel");
    }

    #[test]
    fn memory_dc_does_not_redirect_directdraw_textout() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let frame = cpu.mem.alloc(512);
        cpu.ddraw.surfaces.push(crate::ddraw::Surface {
            address: frame, width: 16, height: 16, bpp: 16, pitch: 32, primary: true,
            src_blt_key: None, dst_blt_key: None,
        });
        cpu.ddraw.dc_surface = Some(0);
        let memory_dc = dispatch(&mut cpu, "gdi32.dll", "CreateCompatibleDC", &[0], 0);
        assert_ne!(memory_dc, 0x10001);
        dispatch(&mut cpu, "gdi32.dll", "SetTextColor", &[memory_dc, 0], 0);
        let text = cpu.mem.alloc_string("A");
        assert_eq!(dispatch(&mut cpu, "gdi32.dll", "TextOutA", &[0x10001, 0, 0, text, 1], 0), 1);
        assert!(cpu.mem.read_bytes(frame, 512).into_iter().any(|b| b != 0));
    }

    #[test]
    fn unresolved_or_unsupported_memory_dc_preserves_directdraw_text_fallback() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let frame = cpu.mem.alloc(512);
        cpu.ddraw.surfaces.push(crate::ddraw::Surface {
            address: frame, width: 16, height: 16, bpp: 16, pitch: 32, primary: true,
            src_blt_key: None, dst_blt_key: None,
        });
        cpu.ddraw.dc_surface = Some(0);
        let dc = dispatch(&mut cpu, "gdi32.dll", "CreateCompatibleDC", &[0], 0);
        let text = cpu.mem.alloc_string("A");
        let rect = cpu.mem.alloc(16);
        cpu.mem.write_u32(rect + 8, 16);
        cpu.mem.write_u32(rect + 12, 16);
        let draw = |cpu: &mut Cpu| {
            dispatch(cpu, "user32.dll", "DrawTextA", &[dc, text, 1, rect, 32], 0)
        };
        let new_dib = |cpu: &mut Cpu, bpp: u16| {
            let info = cpu.mem.alloc(48);
            let out = cpu.mem.alloc(4);
            cpu.mem.write_u32(info, 40);
            cpu.mem.write_u32(info + 4, 16);
            cpu.mem.write_u32(info + 8, (-16_i32) as u32);
            cpu.mem.write_u16(info + 12, 1);
            cpu.mem.write_u16(info + 14, bpp);
            dispatch(cpu, "gdi32.dll", "CreateDIBSection", &[0, info, 0, out, 0, 0], 0)
        };
        let reset = |cpu: &mut Cpu| {
            for i in 0..512 { cpu.mem.write_u8(frame + i, 0); }
        };
        assert_eq!(draw(&mut cpu), 0);
        assert!(cpu.mem.read_bytes(frame, 512).into_iter().any(|b| b != 0),
            "memory DC with no bitmap retains old fallback");
        reset(&mut cpu);

        let mono = new_dib(&mut cpu, 1);
        let unsupported = new_dib(&mut cpu, 16);
        dispatch(&mut cpu, "gdi32.dll", "SelectObject", &[dc, mono], 0);
        assert_ne!(draw(&mut cpu), 0);
        let previous_mask = cpu.mem.read_bytes(mono, 64);
        dispatch(&mut cpu, "gdi32.dll", "SelectObject", &[dc, unsupported], 0);
        assert_eq!(draw(&mut cpu), 0);
        assert!(cpu.mem.read_bytes(frame, 512).into_iter().any(|b| b != 0),
            "another DIB must not leave the old mask selected");
        assert_eq!(cpu.mem.read_bytes(mono, 64), previous_mask);
        reset(&mut cpu);

        dispatch(&mut cpu, "gdi32.dll", "SelectObject", &[dc, mono], 0);
        let font = dispatch(&mut cpu, "gdi32.dll", "CreateFontIndirectA", &[0], 0);
        dispatch(&mut cpu, "gdi32.dll", "SelectObject", &[dc, font], 0);
        assert_ne!(draw(&mut cpu), 0, "font selection leaves selected bitmap intact");
        assert_eq!(dispatch(&mut cpu, "gdi32.dll", "DeleteObject", &[mono], 0), 1);
        assert_eq!(draw(&mut cpu), 0);
        assert!(cpu.mem.read_bytes(frame, 512).into_iter().any(|b| b != 0),
            "deleted bitmap must not route writes to old storage");
    }

    #[test]
    fn gdi_flush_reports_success_for_synchronous_drawing() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.last_error = 123;
        let stack = cpu.mem.stack_top() - 0x80;
        cpu.sr(Reg::Esp, stack);
        cpu.push_u32(0x0040_1000);
        assert_eq!(call_import(&mut cpu, "gdi32.dll", "GdiFlush"), 0x0040_1000);
        assert_eq!(cpu.r(Reg::Eax), 1, "synchronous GDI flush must succeed");
        assert_eq!(cpu.r(Reg::Esp), stack);
        assert_eq!(cpu.last_error, 123);
    }

    #[test]
    fn every_import_of_the_game_has_an_answer() {
        for (dll, name, _) in SUPPORTED {
            let count = arg_count(dll, name);
            assert!(count.is_some(), "{dll}!{name} has no count");
        }
    }

    #[test]
    fn the_unwind_marks_the_record_of_the_exception_and_not_the_code_of_the_game() {
        // RtlUnwind takes the frame where the unwinding stops, the
        // address the game comes back to, the record of the exception and
        // the context of the dispatcher: the flag of the unwinding goes
        // in the record of the exception.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let record = cpu.mem.alloc(0x50);
        cpu.mem.write_u32(record, crate::seh::CXX);
        cpu.mem.write_u32(record + 4, 1);
        let back = 0x0040_1000;
        // The code of the game is at the address it comes back to.
        let code = 0xfd24_0440;
        cpu.mem.write_u32(back, code);
        cpu.mem.write_u32(back + 4, code);
        dispatch(
            &mut cpu,
            "kernel32.dll",
            "RtlUnwind",
            &[0, back, record, 0],
            0x0050_0000,
        );
        // The record says that the exception is on its way out.
        assert_eq!(cpu.mem.read_u32(record + 4), 1 | crate::seh::UNWINDING);
        // The code of the game is left as it was.
        assert_eq!(cpu.mem.read_u32(back + 4), code);
    }

    #[test]
    fn a_message_to_a_thread_carries_the_message_and_its_details() {
        // PostThreadMessageA(idThread, Msg, wParam, lParam): the message
        // and its two details are the three arguments after the thread.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let posted = dispatch(
            &mut cpu,
            "user32.dll",
            "PostThreadMessageA",
            &[1, 0x801, 1, 0],
            0,
        );
        let message = cpu.window.take().unwrap();
        assert_eq!(posted, 1);
        assert_eq!(
            (message.hwnd, message.message, message.wparam, message.lparam),
            (0, 0x801, 1, 0)
        );
    }

    #[test]
    fn a_mutex_and_a_semaphore_have_a_handle_each() {
        // The mutex and the semaphore of the game are things of their
        // own: each one has its handle, and an event of the threads.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let mutex = dispatch(&mut cpu, "kernel32.dll", "CreateMutexA", &[0, 1, 0], 0);
        let semaphore = dispatch(&mut cpu, "kernel32.dll", "CreateSemaphoreA", &[0, 0, 1, 0], 0);
        assert_ne!(mutex, semaphore);
        assert!(cpu.threads.is_event(mutex) && cpu.threads.is_event(semaphore));
    }

    #[test]
    fn a_wait_on_a_mutex_answers_at_once() {
        // The mutex is free and the wait gets it: the game goes on with
        // the number 0 and without giving its turn.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let mutex = dispatch(&mut cpu, "kernel32.dll", "CreateMutexA", &[0, 1, 0], 0);
        let waited = dispatch(&mut cpu, "kernel32.dll", "WaitForSingleObject", &[mutex, 300_000], 0);
        assert_eq!(waited, 0);
        assert!(!cpu.yielded);
    }

    #[test]
    fn a_semaphore_with_no_place_makes_the_wait_stop() {
        // The game makes the semaphore with no place (lInitialCount zero):
        // the wait does not answer, the thread gives its turn, and the
        // wait of no time at all is a timeout.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let semaphore = dispatch(&mut cpu, "kernel32.dll", "CreateSemaphoreA", &[0, 0, 1, 0], 0);
        let waited = dispatch(
            &mut cpu,
            "kernel32.dll",
            "WaitForSingleObject",
            &[semaphore, 300_000],
            0,
        );
        assert_eq!(waited, 0);
        assert!(cpu.yielded);
        assert!(matches!(
            cpu.waiting,
            Some(crate::threads::Wait::Event { handle, .. }) if handle == semaphore
        ));
        cpu.yielded = false;
        cpu.waiting = None;
        let again = dispatch(
            &mut cpu,
            "kernel32.dll",
            "WaitForSingleObject",
            &[semaphore, 0],
            0,
        );
        assert_eq!(again, 0x0000_0102);
    }

    #[test]
    fn a_release_gives_the_place_of_the_semaphore_and_wakes() {
        // ReleaseSemaphore gives the place back, says how many there were
        // and the thread that waits for it wakes up with the place in its
        // hand: the semaphore is empty again.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let semaphore = dispatch(&mut cpu, "kernel32.dll", "CreateSemaphoreA", &[0, 0, 1, 0], 0);
        assert!(!cpu.threads.ready(semaphore, cpu.thread_id));
        let previous = 0x0041_0000;
        let released = dispatch(
            &mut cpu,
            "kernel32.dll",
            "ReleaseSemaphore",
            &[semaphore, 1, previous],
            0,
        );
        assert_eq!(released, 1);
        assert_eq!(cpu.mem.read_u32(previous), 0);
        assert!(cpu.threads.ready(semaphore, cpu.thread_id));
        let waited = dispatch(
            &mut cpu,
            "kernel32.dll",
            "WaitForSingleObject",
            &[semaphore, 300_000],
            0,
        );
        assert_eq!(waited, 0);
        assert!(!cpu.yielded);
        assert!(!cpu.threads.ready(semaphore, cpu.thread_id));
    }

    #[test]
    fn the_game_can_release_its_mutex() {
        // ReleaseMutex takes one argument and answers 1, the way
        // ReleaseSemaphore does.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let mutex = dispatch(&mut cpu, "kernel32.dll", "CreateMutexA", &[0, 1, 0], 0);
        assert_eq!(arg_count("kernel32.dll", "ReleaseMutex"), Some(1));
        assert_eq!(dispatch(&mut cpu, "kernel32.dll", "ReleaseMutex", &[mutex], 0), 1);
    }

    #[test]
    fn a_thread_sent_elsewhere_does_not_give_its_turn() {
        // The dispatcher of the exceptions sends the game to the handler
        // that took the exception: the thread goes on there, and the
        // slice must not take its turn and lose that place.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.sr(Reg::Esp, 0x0050_0000);
        cpu.slice = SLICE;
        cpu.redirect = Some(0x0040_2000);
        cpu.mem.write_u32(0x0050_0000, 0x0040_1000);
        call_import(&mut cpu, "KERNEL32.dll", "GetCurrentThreadId");
        assert!(!cpu.yielded);
        assert_eq!(cpu.redirect, Some(0x0040_2000));
    }

    #[test]
    fn a_thread_that_never_waits_gives_its_turn_after_a_slice() {
        // A thread that calls the system over and over gives its turn to
        // the others, the way Windows takes the processor from it; a
        // thread inside a critical section keeps its turn, because the
        // critical sections are not held here.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.sr(Reg::Esp, 0x0050_0000);
        let call = |cpu: &mut Cpu, name: &str, arg: u32| {
            let esp = cpu.r(Reg::Esp);
            cpu.mem.write_u32(esp, 0x0040_1000);
            cpu.mem.write_u32(esp + 4, arg);
            call_import(cpu, "KERNEL32.dll", name)
        };
        call(&mut cpu, "EnterCriticalSection", 0x0041_0000);
        for _ in 0..(2 * SLICE) {
            call(&mut cpu, "GetCurrentThreadId", 0);
            assert!(!cpu.yielded);
        }
        call(&mut cpu, "LeaveCriticalSection", 0x0041_0000);
        let mut turns = 0;
        for _ in 0..SLICE {
            call(&mut cpu, "GetCurrentThreadId", 0);
            if cpu.yielded {
                turns += 1;
                cpu.yielded = false;
                cpu.redirect = None;
            }
        }
        assert_eq!(turns, 1);
    }

    #[test]
    fn co_initialize_ex_takes_two_arguments_and_answers_ok() {
        // The game asks ole32 for CoInitializeEx with GetProcAddress and
        // calls it with pvReserved and dwCoInit zero; when the name is
        // not there it calls CoInitialize with one argument. Both answer
        // S_OK, and the game does not look at the answer: it only counts
        // the calls in its object.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        assert_eq!(arg_count("ole32.dll", "CoInitializeEx"), Some(2));
        assert_eq!(arg_count("ole32.dll", "CoInitialize"), Some(1));
        // The address the call comes back to and the two arguments come
        // off the stack, the way Windows takes them.
        cpu.sr(Reg::Esp, 0x0050_0000);
        cpu.mem.write_u32(0x0050_0000, 0x0040_1000);
        cpu.mem.write_u32(0x0050_0004, 0);
        cpu.mem.write_u32(0x0050_0008, 0);
        assert_eq!(call_import(&mut cpu, "ole32.dll", "CoInitializeEx"), 0x0040_1000);
        assert_eq!(cpu.r(Reg::Esp), 0x0050_000c);
        assert_eq!(cpu.r(Reg::Eax), 0);
        assert_eq!(
            dispatch(&mut cpu, "ole32.dll", "CoInitialize", &[0], 0x0050_0000),
            0
        );
    }
}
