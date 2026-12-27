//! The data of the devices: the state of the keys, the events of the
//! mouse and the way the game reads them.

use super::*;
pub(super) fn acquire(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 1);
    if let Some(id) = device_id_of(cpu, args[0]) {
        cpu.dinput.devices[id].acquired = true;
    }
    finish(cpu, DI_OK, continuation)
}

pub(super) fn unacquire(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 1);
    if let Some(id) = device_id_of(cpu, args[0]) {
        cpu.dinput.devices[id].acquired = false;
    }
    finish(cpu, DI_OK, continuation)
}

pub(super) fn get_device_state(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    let Some(id) = device_id_of(cpu, args[0]) else {
        return finish(cpu, DIERR_INVALIDPARAM, continuation);
    };
    let (kind, acquired) = {
        let dev = &cpu.dinput.devices[id];
        (dev.kind, dev.acquired)
    };
    if !acquired {
        return finish(cpu, DIERR_NOTACQUIRED, continuation);
    }
    let size = args[1];
    let data = args[2];
    if data != 0 && size > 0 {
        cpu.mem.bytes_mut(data, size as usize).fill(0);
        match kind {
            DeviceKind::Mouse => {
                if size >= 16 {
                    let (dx, dy, dz) = cpu.window.take_mouse_state_deltas();
                    let buttons = cpu.window.mouse_buttons_mask();
                    cpu.mem.write_u32(data, dx as u32);
                    cpu.mem.write_u32(data + 4, dy as u32);
                    cpu.mem.write_u32(data + 8, dz as u32);
                    cpu.mem
                        .write_u8(data + 12, if buttons & 0x0001 != 0 { 0x80 } else { 0 });
                    cpu.mem
                        .write_u8(data + 13, if buttons & 0x0002 != 0 { 0x80 } else { 0 });
                    cpu.mem
                        .write_u8(data + 14, if buttons & 0x0010 != 0 { 0x80 } else { 0 });
                }
            }
            DeviceKind::Keyboard => {
                let held: Vec<u32> = cpu.window.keys.clone();
                for vk in held {
                    if let Some(dik) = crate::window::vk_to_dik(vk) {
                        if (dik as u32) < size {
                            cpu.mem.write_u8(data + dik as u32, 0x80);
                        }
                    }
                }
            }
            DeviceKind::Joystick => {}
        }
    }
    finish(cpu, DI_OK, continuation)
}

/// `GetDeviceData(this, cbObjectData, rgdod, pdwInOut, dwFlags)`.
pub(super) fn get_device_data(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 5);
    let Some(id) = device_id_of(cpu, args[0]) else {
        return finish(cpu, DIERR_INVALIDPARAM, continuation);
    };
    let (kind, acquired) = {
        let dev = &cpu.dinput.devices[id];
        (dev.kind, dev.acquired)
    };
    if !acquired {
        return finish(cpu, DIERR_NOTACQUIRED, continuation);
    }
    let size = args[1];
    let buffer = args[2];
    let count_pointer = args[3];
    let flags = args[4];
    if count_pointer != 0 {
        let capacity = cpu.mem.read_u32(count_pointer);
        if buffer == 0 {
            let waiting = match kind {
                DeviceKind::Mouse => cpu.window.mouse_events_waiting() as u32,
                DeviceKind::Keyboard => cpu.window.key_events_waiting() as u32,
                DeviceKind::Joystick => 0,
            };
            let count = if capacity == u32::MAX {
                waiting
            } else {
                waiting.min(capacity)
            };
            cpu.mem.write_u32(count_pointer, count);
        } else if size >= 16 {
            let peek = flags & 1 != 0;
            let events = match kind {
                DeviceKind::Mouse => cpu.window.take_mouse_events(capacity as usize, peek),
                DeviceKind::Keyboard => cpu.window.take_key_events(capacity as usize, peek),
                DeviceKind::Joystick => Vec::new(),
            };
            let timestamp = crate::win32::tick_count();
            for (index, (offset, data)) in events.iter().enumerate() {
                let at = buffer + index as u32 * 16;
                let seq = cpu.dinput.next_sequence();
                cpu.mem.write_u32(at, *offset);
                cpu.mem.write_u32(at + 4, *data);
                cpu.mem.write_u32(at + 8, timestamp);
                cpu.mem.write_u32(at + 12, seq);
            }
            cpu.mem.write_u32(count_pointer, events.len() as u32);
        } else {
            cpu.mem.write_u32(count_pointer, 0);
        }
    }
    finish(cpu, DI_OK, continuation)
}

pub(super) fn set_data_format(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if let Some(id) = device_id_of(cpu, args[0]) {
        if args[1] != 0 && cpu.mem.is_readable(args[1], 16) {
            let data_size = cpu.mem.read_u32(args[1] + 12);
            cpu.dinput.devices[id].data_format_size = data_size;
        }
    }
    finish(cpu, DI_OK, continuation)
}

pub(super) fn set_event_notification(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    let event_handle = args[1];
    if let Some(id) = device_id_of(cpu, args[0]) {
        cpu.dinput.devices[id].event_handle = event_handle;
        if event_handle != 0 {
            notify_events(cpu);
        }
    }
    finish(cpu, DI_OK, continuation)
}

pub(super) fn set_cooperative_level(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    if let Some(id) = device_id_of(cpu, args[0]) {
        let dev = &mut cpu.dinput.devices[id];
        dev.cooperative_hwnd = args[1];
        dev.cooperative_flags = args[2];
    }
    finish(cpu, DI_OK, continuation)
}

pub(super) fn get_device_info(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    let Some(id) = device_id_of(cpu, args[0]) else {
        return finish(cpu, DIERR_INVALIDPARAM, continuation);
    };
    if args[1] == 0 {
        return finish(cpu, DIERR_INVALIDPARAM, continuation);
    }
    let kind = cpu.dinput.devices[id].kind;
    write_device_instance(cpu, args[1], kind);
    finish(cpu, DI_OK, continuation)
}

