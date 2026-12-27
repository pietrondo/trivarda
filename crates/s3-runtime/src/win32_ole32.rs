//! The objects of COM that the game asks for.

use super::*;

pub(super) fn dispatch_ole32(cpu: &mut Cpu, dll: &str, name: &str, args: &[u32], _stack: u32) -> u32 {
    match (dll, name) {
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
        _ => win32_registry::dispatch_registry(cpu, dll, name, args, _stack),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
