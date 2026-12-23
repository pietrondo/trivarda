//! DirectInput: mouse, keyboard, and joystick COM devices for the guest.
//!
//! `S3.EXE` loads `dinput.dll` dynamically (`0x005B9EC0`), resolves
//! `DirectInputCreateA`, creates `GUID_SysMouse` (`0x0065B388`), configures
//! `DIPROP_BUFFERSIZE`, `SetDataFormat`, `SetEventNotification`, and
//! `SetCooperativeLevel`, acquires the device, and reads buffered 16-byte
//! `DIDEVICEOBJECTDATA` records in `0x004048AF..0x00404FAF` / `0x0045CE10`.
//! `GUID_SysKeyboard` (`0x0065B398`) is also present in `.rdata` and mapped
//! from the runtime's window key state and transition buffer.

use crate::ddraw::{build_vtable, call_back, finish, pop_frame, query_interface, simple_method};
use crate::dinput_table::{DIRECTINPUTDEVICE_METHODS, DIRECTINPUT_METHODS};
use crate::{Cpu, Reg};

const DI_OK: u32 = 0;
const DI_NOTATTACHED: u32 = 1;
const DIERR_NOTACQUIRED: u32 = 0x8007_000C;
const DIERR_INVALIDPARAM: u32 = 0x8007_0057;
const DIERR_UNSUPPORTED: u32 = 0x8000_4001;
const DIENUM_STOP: u32 = 0;

const DIDEVTYPE_MOUSE: u32 = 2;
const DIDEVTYPE_KEYBOARD: u32 = 3;
const DIDEVTYPE_JOYSTICK: u32 = 4;
const DIDC_ATTACHED: u32 = 0x0000_0001;

const DIPROP_BUFFERSIZE: u32 = 1;
const DIPROP_AXISMODE: u32 = 2;
const DIPROP_GRANULARITY: u32 = 3;
const DIPROP_RANGE: u32 = 4;
const DIPROPAXISMODE_REL: u32 = 1;

const DIDEVICEINSTANCEA_SIZE: u32 = 580;
const DEFAULT_BUFFER_SIZE: u32 = 16;

const GUID_SYS_MOUSE: [u8; 16] = [
    0x60, 0x2B, 0x1D, 0x6F, 0xA0, 0xD5, 0xCF, 0x11, 0xBF, 0xC7, 0x44, 0x45, 0x53, 0x54, 0x00, 0x00,
];
const GUID_SYS_KEYBOARD: [u8; 16] = [
    0x61, 0x2B, 0x1D, 0x6F, 0xA0, 0xD5, 0xCF, 0x11, 0xBF, 0xC7, 0x44, 0x45, 0x53, 0x54, 0x00, 0x00,
];
const GUID_JOYSTICK: [u8; 16] = [
    0x70, 0x2B, 0x1D, 0x6F, 0xA0, 0xD5, 0xCF, 0x11, 0xBF, 0xC7, 0x44, 0x45, 0x53, 0x54, 0x00, 0x00,
];

/// Device class represented by a guest `IDirectInputDevice`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceKind {
    Mouse,
    Keyboard,
    Joystick,
}

impl DeviceKind {
    fn guid(self) -> &'static [u8; 16] {
        match self {
            DeviceKind::Mouse => &GUID_SYS_MOUSE,
            DeviceKind::Keyboard => &GUID_SYS_KEYBOARD,
            DeviceKind::Joystick => &GUID_JOYSTICK,
        }
    }

    fn dev_type(self) -> u32 {
        match self {
            DeviceKind::Mouse => DIDEVTYPE_MOUSE,
            DeviceKind::Keyboard => DIDEVTYPE_KEYBOARD,
            DeviceKind::Joystick => DIDEVTYPE_JOYSTICK,
        }
    }

    fn instance_name(self) -> &'static str {
        match self {
            DeviceKind::Mouse => "Mouse",
            DeviceKind::Keyboard => "Keyboard",
            DeviceKind::Joystick => "Joystick",
        }
    }

    fn product_name(self) -> &'static str {
        match self {
            DeviceKind::Mouse => "System Mouse",
            DeviceKind::Keyboard => "System Keyboard",
            DeviceKind::Joystick => "Virtual Joystick",
        }
    }
}

/// State tracked for one created `IDirectInputDevice`.
#[derive(Clone, Debug)]
pub struct Device {
    pub kind: DeviceKind,
    pub acquired: bool,
    pub buffer_size: u32,
    pub axis_mode: u32,
    pub event_handle: u32,
    pub cooperative_hwnd: u32,
    pub cooperative_flags: u32,
    pub data_format_size: u32,
    pub ref_count: u32,
}

/// Stateful DirectInput subsystem owned by `Cpu`.
pub struct Dinput {
    pub devices: Vec<Device>,
    sequence: u32,
}

impl Default for Dinput {
    fn default() -> Self {
        Self::new()
    }
}

impl Dinput {
    pub fn new() -> Dinput {
        Dinput {
            devices: Vec::new(),
            sequence: 1,
        }
    }

    fn next_sequence(&mut self) -> u32 {
        let seq = self.sequence;
        self.sequence = self.sequence.wrapping_add(1);
        seq
    }
}

/// Signals event handles registered with `SetEventNotification` for acquired
/// devices that currently have buffered input waiting.
pub fn notify_events(cpu: &mut Cpu) {
    let mouse_waiting = cpu.window.mouse_events_waiting() > 0;
    let key_waiting = cpu.window.key_events_waiting() > 0;
    if !mouse_waiting && !key_waiting {
        return;
    }
    let handles: Vec<u32> = cpu
        .dinput
        .devices
        .iter()
        .filter_map(|device| {
            if !device.acquired || device.event_handle == 0 {
                return None;
            }
            let ready = match device.kind {
                DeviceKind::Mouse => mouse_waiting,
                DeviceKind::Keyboard => key_waiting,
                DeviceKind::Joystick => false,
            };
            ready.then_some(device.event_handle)
        })
        .collect();
    for handle in handles {
        cpu.threads.set_event(handle, true);
    }
}

/// `DirectInputCreateA(hinst, dwVersion, &ppDI, pUnkOuter)`.
pub fn direct_input_create(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 4);
    if crate::win32::trace_wanted("dinput", "DirectInputCreateA") {
        eprintln!(
            "dinput DirectInputCreateA version=0x{:X} out=0x{:08X} t{}",
            args[1], args[2], cpu.thread_id
        );
    }
    let object = make_object(cpu, "di", DIRECTINPUT_METHODS, 0);
    if args[2] != 0 {
        cpu.mem.write_u32(args[2], object);
    }
    finish(cpu, DI_OK, continuation)
}

fn make_object(cpu: &mut Cpu, kind: &str, methods: &[(&str, u32)], id: u32) -> u32 {
    let vtable = build_vtable(cpu, kind, methods);
    let object = cpu.mem.alloc(8);
    cpu.mem.write_u32(object, vtable);
    cpu.mem.write_u32(object + 4, id);
    object
}

fn device_id_of(cpu: &Cpu, object: u32) -> Option<usize> {
    if object == 0 || !cpu.mem.is_readable(object + 4, 4) {
        return None;
    }
    let id = cpu.mem.read_u32(object + 4) as usize;
    (id < cpu.dinput.devices.len()).then_some(id)
}

fn classify_guid(cpu: &Cpu, pointer: u32) -> Option<DeviceKind> {
    if pointer == 0 || !cpu.mem.is_readable(pointer, 16) {
        return None;
    }
    let bytes = cpu.mem.bytes(pointer, 16);
    if bytes == GUID_SYS_MOUSE {
        Some(DeviceKind::Mouse)
    } else if bytes == GUID_SYS_KEYBOARD {
        Some(DeviceKind::Keyboard)
    } else if bytes == GUID_JOYSTICK {
        Some(DeviceKind::Joystick)
    } else if bytes.iter().all(|b| *b == 0) {
        // Zeroed/unspecified GUID defaults to Mouse for compatibility with
        // minimal callers.
        Some(DeviceKind::Mouse)
    } else {
        None
    }
}

fn write_fixed_cstr(cpu: &mut Cpu, addr: u32, max_len: usize, text: &str) {
    let mut buf = vec![0u8; max_len];
    let bytes = text.as_bytes();
    let take = bytes.len().min(max_len.saturating_sub(1));
    buf[..take].copy_from_slice(&bytes[..take]);
    cpu.mem.write_bytes(addr, &buf);
}

fn write_device_instance(cpu: &mut Cpu, addr: u32, kind: DeviceKind) {
    cpu.mem
        .bytes_mut(addr, DIDEVICEINSTANCEA_SIZE as usize)
        .fill(0);
    cpu.mem.write_u32(addr, DIDEVICEINSTANCEA_SIZE);
    cpu.mem.write_bytes(addr + 4, kind.guid());
    cpu.mem.write_bytes(addr + 20, kind.guid());
    cpu.mem.write_u32(addr + 36, kind.dev_type());
    write_fixed_cstr(cpu, addr + 40, 260, kind.instance_name());
    write_fixed_cstr(cpu, addr + 300, 260, kind.product_name());
}

/// Methods of `IDirectInput`.
pub fn di_method(cpu: &mut Cpu, slot: u32) -> u32 {
    if let Some((name, _)) = DIRECTINPUT_METHODS.get(slot as usize) {
        if crate::win32::trace_wanted("dinput", name) {
            eprintln!("dinput IDirectInput::{name} t{}", cpu.thread_id);
        }
    }
    match slot {
        0 => query_interface(cpu),
        1 => references(cpu, 1),
        2 => references(cpu, 0),
        3 => create_device(cpu),
        4 => enum_devices(cpu),
        5 => get_device_status(cpu),
        _ => simple_method(cpu, DIRECTINPUT_METHODS, slot),
    }
}

/// Methods of `IDirectInputDevice`.
pub fn device_method(cpu: &mut Cpu, slot: u32) -> u32 {
    if let Some((name, _)) = DIRECTINPUTDEVICE_METHODS.get(slot as usize) {
        if crate::win32::trace_wanted("dinput", name) {
            eprintln!("dinput IDirectInputDevice::{name} t{}", cpu.thread_id);
        }
    }
    match slot {
        0 => query_interface(cpu),
        1 => device_add_ref(cpu),
        2 => device_release(cpu),
        3 => get_capabilities(cpu),
        5 => get_property(cpu),
        6 => set_property(cpu),
        7 => acquire(cpu),
        8 => unacquire(cpu),
        9 => get_device_state(cpu),
        10 => get_device_data(cpu),
        11 => set_data_format(cpu),
        12 => set_event_notification(cpu),
        13 => set_cooperative_level(cpu),
        15 => get_device_info(cpu),
        _ => simple_method(cpu, DIRECTINPUTDEVICE_METHODS, slot),
    }
}

fn references(cpu: &mut Cpu, count: u32) -> u32 {
    let (_, continuation) = pop_frame(cpu, 1);
    finish(cpu, count, continuation)
}

fn create_device(cpu: &mut Cpu) -> u32 {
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

fn enum_devices(cpu: &mut Cpu) -> u32 {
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

fn get_device_status(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    let status = match classify_guid(cpu, args[1]) {
        Some(DeviceKind::Mouse) | Some(DeviceKind::Keyboard) => DI_OK,
        _ => DI_NOTATTACHED,
    };
    finish(cpu, status, continuation)
}

fn device_add_ref(cpu: &mut Cpu) -> u32 {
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

fn device_release(cpu: &mut Cpu) -> u32 {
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

fn get_capabilities(cpu: &mut Cpu) -> u32 {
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

fn get_property(cpu: &mut Cpu) -> u32 {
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

fn set_property(cpu: &mut Cpu) -> u32 {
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

fn acquire(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 1);
    if let Some(id) = device_id_of(cpu, args[0]) {
        cpu.dinput.devices[id].acquired = true;
    }
    finish(cpu, DI_OK, continuation)
}

fn unacquire(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 1);
    if let Some(id) = device_id_of(cpu, args[0]) {
        cpu.dinput.devices[id].acquired = false;
    }
    finish(cpu, DI_OK, continuation)
}

fn get_device_state(cpu: &mut Cpu) -> u32 {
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
fn get_device_data(cpu: &mut Cpu) -> u32 {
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

fn set_data_format(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if let Some(id) = device_id_of(cpu, args[0]) {
        if args[1] != 0 && cpu.mem.is_readable(args[1], 16) {
            let data_size = cpu.mem.read_u32(args[1] + 12);
            cpu.dinput.devices[id].data_format_size = data_size;
        }
    }
    finish(cpu, DI_OK, continuation)
}

fn set_event_notification(cpu: &mut Cpu) -> u32 {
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

fn set_cooperative_level(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    if let Some(id) = device_id_of(cpu, args[0]) {
        let dev = &mut cpu.dinput.devices[id];
        dev.cooperative_hwnd = args[1];
        dev.cooperative_flags = args[2];
    }
    finish(cpu, DI_OK, continuation)
}

fn get_device_info(cpu: &mut Cpu) -> u32 {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    const ENUM_CB: u32 = 0x0050_4000;
    const BACK: u32 = 0x7FFF_FF00;
    static ENUM_SEEN: Mutex<Vec<(u32, String)>> = Mutex::new(Vec::new());
    static ENUM_STOP_FIRST: Mutex<bool> = Mutex::new(false);

    fn fake_enum_callback(cpu: &mut Cpu, start: u32) -> u32 {
        if start != ENUM_CB {
            return 0;
        }
        let sp = cpu.r(Reg::Esp);
        let lpddi = cpu.mem.read_u32(sp + 4);
        let dev_type = cpu.mem.read_u32(lpddi + 36);
        let name = cpu.mem.read_cstr(lpddi + 40, 260);
        ENUM_SEEN.lock().unwrap().push((dev_type, name));
        let stop = *ENUM_STOP_FIRST.lock().unwrap();
        cpu.sr(Reg::Eax, if stop { DIENUM_STOP } else { 1 });
        BACK
    }

    fn setup() -> (Cpu, u32) {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.sr(Reg::Esp, 0x0050_0000);
        let out = 0x0041_0000;
        for value in [0u32, out, 0x300, 0x0041_0200] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(direct_input_create(&mut cpu), 0x0040_0001);
        assert_eq!(cpu.r(Reg::Eax), DI_OK);
        let di = cpu.mem.read_u32(out);
        (cpu, di)
    }

    fn new_device(cpu: &mut Cpu, di: u32, guid: &[u8; 16]) -> u32 {
        let guid_addr = 0x0041_0210;
        let out = 0x0041_0100;
        cpu.mem.write_bytes(guid_addr, guid);
        for value in [0u32, out, guid_addr, di] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0002);
        assert_eq!(di_method(cpu, 3), 0x0040_0002);
        assert_eq!(cpu.r(Reg::Eax), DI_OK);
        cpu.mem.read_u32(out)
    }

    #[test]
    fn create_device_distinguishes_mouse_keyboard_and_joystick() {
        let (mut cpu, di) = setup();
        let mouse = new_device(&mut cpu, di, &GUID_SYS_MOUSE);
        let keyboard = new_device(&mut cpu, di, &GUID_SYS_KEYBOARD);
        let joystick = new_device(&mut cpu, di, &GUID_JOYSTICK);
        assert_eq!(cpu.dinput.devices[device_id_of(&cpu, mouse).unwrap()].kind, DeviceKind::Mouse);
        assert_eq!(cpu.dinput.devices[device_id_of(&cpu, keyboard).unwrap()].kind, DeviceKind::Keyboard);
        assert_eq!(cpu.dinput.devices[device_id_of(&cpu, joystick).unwrap()].kind, DeviceKind::Joystick);
    }

    #[test]
    fn enum_devices_and_device_status_report_attached_devices() {
        let _guard = crate::GUEST_RUN_LOCK.lock().unwrap();
        crate::set_guest_run(fake_enum_callback);
        ENUM_SEEN.lock().unwrap().clear();
        *ENUM_STOP_FIRST.lock().unwrap() = false;

        let (mut cpu, di) = setup();
        // Enumerate all devices (type 0): Mouse + Keyboard.
        for value in [0u32, 0x1234, ENUM_CB, 0, di] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0010);
        di_method(&mut cpu, 4);
        assert_eq!(cpu.r(Reg::Eax), DI_OK);
        let seen = ENUM_SEEN.lock().unwrap().clone();
        assert_eq!(
            seen,
            vec![
                (DIDEVTYPE_MOUSE, "Mouse".to_string()),
                (DIDEVTYPE_KEYBOARD, "Keyboard".to_string()),
            ]
        );

        // DIENUM_STOP halts after the first device.
        ENUM_SEEN.lock().unwrap().clear();
        *ENUM_STOP_FIRST.lock().unwrap() = true;
        for value in [0u32, 0, ENUM_CB, 0, di] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0011);
        di_method(&mut cpu, 4);
        assert_eq!(ENUM_SEEN.lock().unwrap().len(), 1);

        // Joystick enumeration invokes nothing.
        ENUM_SEEN.lock().unwrap().clear();
        for value in [0u32, 0, ENUM_CB, DIDEVTYPE_JOYSTICK, di] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0012);
        di_method(&mut cpu, 4);
        assert!(ENUM_SEEN.lock().unwrap().is_empty());

        // GetDeviceStatus.
        let g = 0x0041_0300;
        cpu.mem.write_bytes(g, &GUID_SYS_MOUSE);
        cpu.push_u32(g);
        cpu.push_u32(di);
        cpu.push_u32(0x0040_0013);
        di_method(&mut cpu, 5);
        assert_eq!(cpu.r(Reg::Eax), DI_OK);

        cpu.mem.write_bytes(g, &GUID_JOYSTICK);
        cpu.push_u32(g);
        cpu.push_u32(di);
        cpu.push_u32(0x0040_0014);
        di_method(&mut cpu, 5);
        assert_eq!(cpu.r(Reg::Eax), DI_NOTATTACHED);
    }

    #[test]
    fn unacquire_gates_state_and_data_until_reacquired() {
        let (mut cpu, di) = setup();
        let mouse = new_device(&mut cpu, di, &GUID_SYS_MOUSE);
        cpu.push_u32(mouse);
        cpu.push_u32(0x0040_0020);
        device_method(&mut cpu, 8); // Unacquire
        assert_eq!(cpu.r(Reg::Eax), DI_OK);

        for value in [0x0041_0400u32, 16, mouse] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0021);
        device_method(&mut cpu, 9); // GetDeviceState
        assert_eq!(cpu.r(Reg::Eax), DIERR_NOTACQUIRED);

        for value in [0u32, 0x0041_0420, 0x0041_0440, 16, mouse] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0022);
        device_method(&mut cpu, 10); // GetDeviceData
        assert_eq!(cpu.r(Reg::Eax), DIERR_NOTACQUIRED);

        cpu.push_u32(mouse);
        cpu.push_u32(0x0040_0023);
        device_method(&mut cpu, 7); // Acquire
        assert_eq!(cpu.r(Reg::Eax), DI_OK);

        for value in [0x0041_0400u32, 16, mouse] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0024);
        device_method(&mut cpu, 9);
        assert_eq!(cpu.r(Reg::Eax), DI_OK);
    }

    #[test]
    fn properties_round_trip_and_capabilities_and_info_match_kind() {
        let (mut cpu, di) = setup();
        let mouse = new_device(&mut cpu, di, &GUID_SYS_MOUSE);
        let prop = 0x0041_0500;
        cpu.mem.write_u32(prop, 20);
        cpu.mem.write_u32(prop + 4, 16);
        cpu.mem.write_u32(prop + 16, 64);
        for value in [prop, DIPROP_BUFFERSIZE, mouse] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0030);
        device_method(&mut cpu, 6); // SetProperty
        assert_eq!(cpu.r(Reg::Eax), DI_OK);

        cpu.mem.write_u32(prop + 16, 0);
        for value in [prop, DIPROP_BUFFERSIZE, mouse] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0031);
        device_method(&mut cpu, 5); // GetProperty
        assert_eq!(cpu.r(Reg::Eax), DI_OK);
        assert_eq!(cpu.mem.read_u32(prop + 16), 64);

        let caps = 0x0041_0540;
        cpu.mem.write_u32(caps, 44);
        cpu.push_u32(caps);
        cpu.push_u32(mouse);
        cpu.push_u32(0x0040_0032);
        device_method(&mut cpu, 3); // GetCapabilities
        assert_eq!(cpu.r(Reg::Eax), DI_OK);
        assert_eq!(cpu.mem.read_u32(caps + 4), DIDC_ATTACHED);
        assert_eq!(cpu.mem.read_u32(caps + 8), DIDEVTYPE_MOUSE);
        assert_eq!(cpu.mem.read_u32(caps + 12), 3);
        assert_eq!(cpu.mem.read_u32(caps + 16), 3);

        let info = 0x0041_0600;
        cpu.push_u32(info);
        cpu.push_u32(mouse);
        cpu.push_u32(0x0040_0033);
        device_method(&mut cpu, 15); // GetDeviceInfo
        assert_eq!(cpu.r(Reg::Eax), DI_OK);
        assert_eq!(cpu.mem.read_u32(info), DIDEVICEINSTANCEA_SIZE);
        assert_eq!(cpu.mem.read_cstr(info + 40, 260), "Mouse");
    }

    #[test]
    fn mouse_and_keyboard_state_and_buffered_events_work() {
        let (mut cpu, di) = setup();
        let mouse = new_device(&mut cpu, di, &GUID_SYS_MOUSE);
        let keyboard = new_device(&mut cpu, di, &GUID_SYS_KEYBOARD);

        cpu.window.move_mouse(335, 225);
        cpu.window.wheel(120);
        cpu.window.button(1, true);
        cpu.window.button(2, true);
        let state = 0x0041_0700;
        for value in [state, 16, mouse] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0040);
        device_method(&mut cpu, 9);
        assert_eq!(cpu.mem.read_u32(state) as i32, 15);
        assert_eq!(cpu.mem.read_u32(state + 4) as i32, -15);
        assert_eq!(cpu.mem.read_u32(state + 8) as i32, 120);
        assert_eq!(cpu.mem.read_u8(state + 12), 0x80);
        assert_eq!(cpu.mem.read_u8(state + 13), 0x80);
        assert_eq!(cpu.mem.read_u8(state + 14), 0);

        // Second read zeroes deltas while keeping held buttons.
        for value in [state, 16, mouse] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0041);
        device_method(&mut cpu, 9);
        assert_eq!(cpu.mem.read_u32(state) as i32, 0);
        assert_eq!(cpu.mem.read_u8(state + 12), 0x80);

        // Keyboard state and buffered transitions.
        cpu.window.key_event(0x41, true); // 'A' -> DIK_A (0x1E)
        cpu.window.key_event(0x1B, true); // Esc -> DIK_ESCAPE (0x01)
        cpu.window.key_event(0x41, false);
        let kstate = 0x0041_0800;
        for value in [kstate, 256, keyboard] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0042);
        device_method(&mut cpu, 9);
        assert_eq!(cpu.mem.read_u8(kstate + 0x1E), 0);
        assert_eq!(cpu.mem.read_u8(kstate + 0x01), 0x80);

        let events = 0x0041_0900;
        let count = 0x0041_09F0;
        cpu.mem.write_u32(count, 4);
        for value in [0u32, count, events, 16, keyboard] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0043);
        device_method(&mut cpu, 10);
        assert_eq!(cpu.mem.read_u32(count), 3);
        assert_eq!(cpu.mem.read_u32(events), 0x1E);
        assert_eq!(cpu.mem.read_u32(events + 4), 0x80);
        assert_eq!(cpu.mem.read_u32(events + 16), 0x01);
        assert_eq!(cpu.mem.read_u32(events + 20), 0x80);
        assert_eq!(cpu.mem.read_u32(events + 32), 0x1E);
        assert_eq!(cpu.mem.read_u32(events + 36), 0);
        let seq0 = cpu.mem.read_u32(events + 12);
        let seq1 = cpu.mem.read_u32(events + 28);
        let seq2 = cpu.mem.read_u32(events + 44);
        assert!(seq0 < seq1 && seq1 < seq2);
    }

    #[test]
    fn event_notification_signals_wait_event_on_input() {
        let (mut cpu, di) = setup();
        let mouse = new_device(&mut cpu, di, &GUID_SYS_MOUSE);
        let handle = cpu.threads.new_event(true, false);
        assert!(!cpu.threads.ready(handle, 1));
        cpu.push_u32(handle);
        cpu.push_u32(mouse);
        cpu.push_u32(0x0040_0050);
        device_method(&mut cpu, 12); // SetEventNotification
        assert_eq!(cpu.r(Reg::Eax), DI_OK);
        assert!(!cpu.threads.ready(handle, 1));

        cpu.window.move_mouse(340, 240);
        notify_events(&mut cpu);
        assert!(cpu.threads.ready(handle, 1));
    }
}
