//! The threads of the game, the events and the memory of
//! the process.

use super::*;

pub(super) fn dispatch_process(cpu: &mut Cpu, dll: &str, name: &str, args: &[u32], stack: u32) -> u32 {
    match (dll, name) {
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
        _ => win32_library::dispatch_library(cpu, dll, name, args, stack),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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


}
