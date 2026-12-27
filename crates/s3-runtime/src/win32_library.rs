//! The libraries the game loads and the handles of them.

use super::*;

pub(super) fn dispatch_library(cpu: &mut Cpu, dll: &str, name: &str, args: &[u32], _stack: u32) -> u32 {
    match (dll, name) {
        // The libraries the game asks for.
        ("kernel32.dll", "LoadLibraryA") => load_library(cpu, args[0]),
        ("kernel32.dll", "FreeLibrary") => 1,
        ("kernel32.dll", "GetProcAddress") => {
            // The name the game asks for.
            let name = cpu.mem.read_cstr(args[1], 128);
            crate::symbol(&name).unwrap_or(0)
        }
        _ => win32_user32::dispatch_user32(cpu, dll, name, args, _stack),
    }
}

/// The library the game asks for: every one of them is here.
pub(super) fn load_library(cpu: &mut Cpu, _name: u32) -> u32 {
    0x7000_1000 + cpu.ddraw.surfaces.len() as u32
}


/// The block of the environment, in the way the game reads it.
///
/// The wide one is wide: the game looks for the names of the variables
/// with the letters of the system.
pub(super) fn environment_block(cpu: &mut Cpu, wide: bool) -> u32 {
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


pub(super) fn module_handle(cpu: &mut Cpu, name: u32) -> u32 {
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
pub(super) fn loaded_library(asked: &str) -> Option<u32> {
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


#[cfg(test)]
mod tests {
    use super::*;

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


}
