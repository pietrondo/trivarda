//! The devices of DirectInput the game makes, and what it asks of them.

use super::*;
pub(super) fn create_device(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 4);
    let kind = classify_guid(cpu, args[1]).unwrap_or(DeviceKind::Mouse);
    let id = cpu.dinput.devices.len() as u32;
    cpu.dinput.devices.push(Device {
        kind,
        acquired: true,
        buffer_size: DEFAULT_BUFFER_SIZE,
        axis_mode: DIPROPAXISMODE_REL,
        event_handle: 0,
        cooperative_hwnd: 0,
        cooperative_flags: 0,
        data_format_size: 0,
        ref_count: 1,
    });
    let device = make_object(cpu, "didev", DIRECTINPUTDEVICE_METHODS, id);
    if args[2] != 0 {
        cpu.mem.write_u32(args[2], device);
    }
    finish(cpu, DI_OK, continuation)
}

pub(super) fn enum_devices(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 5);
    let dev_type = args[1] & 0xFF;
    let callback = args[2];
    let pv_ref = args[3];
    if callback != 0 {
        let mut matches = Vec::new();
        if dev_type == 0 || dev_type == DIDEVTYPE_MOUSE {
            matches.push(DeviceKind::Mouse);
        }
        if dev_type == 0 || dev_type == DIDEVTYPE_KEYBOARD {
            matches.push(DeviceKind::Keyboard);
        }
        for kind in matches {
            let instance = cpu.mem.alloc(DIDEVICEINSTANCEA_SIZE);
            write_device_instance(cpu, instance, kind);
            let ok = call_back(cpu, callback, &[instance, pv_ref]);
            if !ok || cpu.r(Reg::Eax) == DIENUM_STOP {
                break;
            }
        }
    }
    finish(cpu, DI_OK, continuation)
}

pub(super) fn get_device_status(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    let status = match classify_guid(cpu, args[1]) {
        Some(DeviceKind::Mouse) | Some(DeviceKind::Keyboard) => DI_OK,
        _ => DI_NOTATTACHED,
    };
    finish(cpu, status, continuation)
}

pub(super) fn device_add_ref(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 1);
    let count = match device_id_of(cpu, args[0]) {
        Some(id) => {
            let dev = &mut cpu.dinput.devices[id];
            dev.ref_count = dev.ref_count.saturating_add(1);
            dev.ref_count
        }
        None => 1,
    };
    finish(cpu, count, continuation)
}

pub(super) fn device_release(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 1);
    let count = match device_id_of(cpu, args[0]) {
        Some(id) => {
            let dev = &mut cpu.dinput.devices[id];
            dev.ref_count = dev.ref_count.saturating_sub(1);
            if dev.ref_count == 0 {
                dev.event_handle = 0;
            }
            dev.ref_count
        }
        None => 0,
    };
    finish(cpu, count, continuation)
}

pub(super) fn get_capabilities(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    let Some(id) = device_id_of(cpu, args[0]) else {
        return finish(cpu, DIERR_INVALIDPARAM, continuation);
    };
    let caps = args[1];
    if caps == 0 {
        return finish(cpu, DIERR_INVALIDPARAM, continuation);
    }
    let kind = cpu.dinput.devices[id].kind;
    let size = cpu.mem.read_u32(caps);
    let size = if size >= 24 { size } else { 44 };
    let flags = match kind {
        DeviceKind::Mouse | DeviceKind::Keyboard => DIDC_ATTACHED,
        DeviceKind::Joystick => 0,
    };
    let (axes, buttons) = match kind {
        DeviceKind::Mouse => (3u32, 3u32),
        DeviceKind::Keyboard => (0u32, 128u32),
        DeviceKind::Joystick => (2u32, 0u32),
    };
    cpu.mem.write_u32(caps, size);
    cpu.mem.write_u32(caps + 4, flags);
    cpu.mem.write_u32(caps + 8, kind.dev_type());
    cpu.mem.write_u32(caps + 12, axes);
    cpu.mem.write_u32(caps + 16, buttons);
    cpu.mem.write_u32(caps + 20, 0); // dwPOVs
    finish(cpu, DI_OK, continuation)
}

pub(super) fn get_property(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    let Some(id) = device_id_of(cpu, args[0]) else {
        return finish(cpu, DIERR_INVALIDPARAM, continuation);
    };
    let prop = args[1];
    let header = args[2];
    if header == 0 {
        return finish(cpu, DIERR_INVALIDPARAM, continuation);
    }
    let dev = &cpu.dinput.devices[id];
    let result = match prop {
        DIPROP_BUFFERSIZE => {
            cpu.mem.write_u32(header + 16, dev.buffer_size);
            DI_OK
        }
        DIPROP_AXISMODE => {
            cpu.mem.write_u32(header + 16, dev.axis_mode);
            DI_OK
        }
        DIPROP_GRANULARITY => {
            cpu.mem.write_u32(header + 16, 1);
            DI_OK
        }
        DIPROP_RANGE => {
            cpu.mem.write_u32(header + 16, i32::MIN as u32);
            cpu.mem.write_u32(header + 20, i32::MAX as u32);
            DI_OK
        }
        _ => DIERR_UNSUPPORTED,
    };
    finish(cpu, result, continuation)
}

pub(super) fn set_property(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    let Some(id) = device_id_of(cpu, args[0]) else {
        return finish(cpu, DIERR_INVALIDPARAM, continuation);
    };
    let prop = args[1];
    let header = args[2];
    if header == 0 {
        return finish(cpu, DIERR_INVALIDPARAM, continuation);
    }
    let value = cpu.mem.read_u32(header + 16);
    let dev = &mut cpu.dinput.devices[id];
    match prop {
        DIPROP_BUFFERSIZE => dev.buffer_size = value,
        DIPROP_AXISMODE => dev.axis_mode = value,
        _ => {}
    }
    finish(cpu, DI_OK, continuation)
}
