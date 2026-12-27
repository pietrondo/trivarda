//! The table of the methods of DirectDraw, and the way the game is called
//! back.

use super::*;
/// Builds the table of an object: it points to the functions of the
/// guest that stand for the methods.
pub(crate) fn build_vtable(cpu: &mut Cpu, kind: &str, methods: &[(&str, u32)]) -> u32 {
    let vtable = cpu.mem.alloc((methods.len() * 4) as u32);
    for (slot, _) in methods.iter().enumerate() {
        let name = format!("{kind}:{slot}");
        let address = match crate::symbol(&name) {
            Some(address) => address,
            None => continue,
        };
        cpu.mem.write_u32(vtable + 4 * slot as u32, address);
    }
    vtable
}

/// Takes the frame of the call off the stack: the arguments and the
/// address the game continues at.
pub(crate) fn pop_frame(cpu: &mut Cpu, count: u32) -> (Vec<u32>, u32) {
    let mut args = vec![0u32; count as usize];
    let stack = cpu.r(Reg::Esp);
    for (index, arg) in args.iter_mut().enumerate() {
        *arg = cpu.mem.read_u32(stack + 4 * (index as u32 + 1));
    }
    let continuation = cpu.pop_u32();
    for _ in 0..count {
        cpu.pop_u32();
    }
    (args, continuation)
}

/// Leaves the result of the call in EAX and gives the address back.
pub(crate) fn finish(cpu: &mut Cpu, result: u32, continuation: u32) -> u32 {
    cpu.sr(Reg::Eax, result);
    continuation
}

/// Calls a function of the game, like the ones that list the modes.
pub(crate) fn call_back(cpu: &mut Cpu, function: u32, args: &[u32]) -> bool {
    if function == 0 {
        return true;
    }
    // The address the game comes back to: the runtime knows it.
    const BACK: u32 = 0x7FFF_FF00;
    for arg in args.iter().rev() {
        cpu.push_u32(*arg);
    }
    cpu.push_u32(BACK);
    let back = crate::call_guest(cpu, function);
    back == BACK
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_finds_its_methods_in_the_table_of_the_surface() {
        // The game calls the surface by the place of its method in the
        // table: these are the ones it was seen calling.
        assert_eq!(SURFACE_METHODS.len(), 36);
        assert_eq!(SURFACE_METHODS[5], ("Blt", 6));
        assert_eq!(SURFACE_METHODS[7], ("BltFast", 6));
        assert_eq!(SURFACE_METHODS[11], ("Flip", 3));
        assert_eq!(SURFACE_METHODS[12], ("GetAttachedSurface", 3));
        assert_eq!(SURFACE_METHODS[22], ("GetSurfaceDesc", 2));
        assert_eq!(SURFACE_METHODS[24], ("IsLost", 1));
        assert_eq!(SURFACE_METHODS[25], ("Lock", 5));
        assert_eq!(SURFACE_METHODS[27], ("Restore", 1));
        assert_eq!(SURFACE_METHODS[32], ("Unlock", 2));
    }


}
