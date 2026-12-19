//! DirectInput: the mouse and the keys of the game, with nobody to ask.
//!
//! The game of 1998 asks for DirectInput at run time, with LoadLibraryA
//! and GetProcAddress, and then talks to it with the tables of COM.
//! Here the objects of DirectInput are built in the memory of the guest
//! and their tables point to the functions of this file: no device is
//! there, the mouse and the keys say nothing, and no call fails.

use crate::ddraw::{build_vtable, finish, pop_frame, query_interface, simple_method};
use crate::dinput_table::{DIRECTINPUTDEVICE_METHODS, DIRECTINPUT_METHODS};
use crate::Cpu;

/// The result of a call that worked.
const S_OK: u32 = 0;

/// Creates the object of DirectInput.
///
/// The game asks for it with the address it found in dinput.dll:
/// DirectInputCreateA(hinst, version, &object, outer).
pub fn direct_input_create(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 4);
    let object = make_object(cpu, "di", DIRECTINPUT_METHODS);
    if args[2] != 0 {
        cpu.mem.write_u32(args[2], object);
    }
    finish(cpu, S_OK, continuation)
}

/// Makes an object whose table points to the functions of the runtime.
fn make_object(cpu: &mut Cpu, kind: &str, methods: &[(&str, u32)]) -> u32 {
    let vtable = build_vtable(cpu, kind, methods);
    let object = cpu.mem.alloc(4);
    cpu.mem.write_u32(object, vtable);
    object
}

/// The methods of the object of DirectInput.
pub fn di_method(cpu: &mut Cpu, slot: u32) -> u32 {
    match slot {
        0 => query_interface(cpu),
        1 => references(cpu, 1),
        2 => references(cpu, 0),
        3 => create_device(cpu),
        _ => simple_method(cpu, DIRECTINPUT_METHODS, slot),
    }
}

/// The methods of a device of DirectInput.
pub fn device_method(cpu: &mut Cpu, slot: u32) -> u32 {
    match slot {
        0 => query_interface(cpu),
        1 => references(cpu, 1),
        2 => references(cpu, 0),
        9 => get_device_state(cpu),
        10 => get_device_data(cpu),
        _ => simple_method(cpu, DIRECTINPUTDEVICE_METHODS, slot),
    }
}

/// How many objects point at this one.
fn references(cpu: &mut Cpu, count: u32) -> u32 {
    let (_, continuation) = pop_frame(cpu, 1);
    finish(cpu, count, continuation)
}

/// Makes the device the game asks for: the object is there, the device
/// is not, and nobody presses anything.
fn create_device(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 4);
    let device = make_object(cpu, "didev", DIRECTINPUTDEVICE_METHODS);
    if args[2] != 0 {
        cpu.mem.write_u32(args[2], device);
    }
    finish(cpu, S_OK, continuation)
}

/// The state of the keys and of the mouse: nothing was pressed.
fn get_device_state(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    let data = args[2];
    if data != 0 {
        for offset in 0..args[1] {
            cpu.mem.write_u8(data + offset, 0);
        }
    }
    finish(cpu, S_OK, continuation)
}

/// The events of the device: the mouse movements buffered since the last read.
///
/// GetDeviceData(this, cbObjectData, rgdod, pdwInOut, dwFlags). A call with
/// no buffer and `-1` as count asks how many events wait; `DIGDD_PEEK` (1)
/// leaves them in the buffer. Each event is a DIDEVICEOBJECTDATA of 16 bytes:
/// dwOfs (0 for X, 4 for Y), dwData (the movement), dwTime, dwSequence.
fn get_device_data(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 5);
    let size = args[1];
    let buffer = args[2];
    let count_pointer = args[3];
    let flags = args[4];
    if count_pointer != 0 {
        let capacity = cpu.mem.read_u32(count_pointer);
        if buffer == 0 {
            let waiting = cpu.window.mouse_events_waiting() as u32;
            let count = if capacity == u32::MAX {
                waiting
            } else {
                waiting.min(capacity)
            };
            cpu.mem.write_u32(count_pointer, count);
        } else if size >= 16 {
            let peek = flags & 1 != 0;
            let events = cpu.window.take_mouse_events(capacity as usize, peek);
            for (index, (offset, data)) in events.iter().enumerate() {
                let at = buffer + index as u32 * 16;
                cpu.mem.write_u32(at, *offset);
                cpu.mem.write_u32(at + 4, *data);
                cpu.mem.write_u32(at + 8, 0);
                cpu.mem.write_u32(at + 12, 0);
            }
            cpu.mem.write_u32(count_pointer, events.len() as u32);
        } else {
            cpu.mem.write_u32(count_pointer, 0);
        }
    }
    finish(cpu, S_OK, continuation)
}
