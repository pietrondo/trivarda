//! The calls of the kernel of Windows: the process, the heap
//! and the memory of it.

use super::*;

pub(super) fn dispatch_kernel(cpu: &mut Cpu, dll: &str, name: &str, args: &[u32], _stack: u32) -> u32 {
    match (dll, name) {
        ("kernel32.dll", "GetTickCount") => tick_count(),
        // The time of the multimedia timer is the time of the game: the
        // game counts its minutes from it.
        ("_inmm.dll", "timeGetTime") => game_time(),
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
        _ => win32_files::dispatch_files(cpu, dll, name, args, _stack),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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


}
