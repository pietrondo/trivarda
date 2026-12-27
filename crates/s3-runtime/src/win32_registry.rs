//! The registry of the guest, with the settings of the game.

use super::*;

pub(super) fn dispatch_registry(cpu: &mut Cpu, dll: &str, name: &str, args: &[u32], _stack: u32) -> u32 {
    match (dll, name) {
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
        _ => win32_misc::dispatch_misc(cpu, dll, name, args, _stack),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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


}
