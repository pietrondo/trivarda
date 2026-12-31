//! The calls that belong to no other library.

use super::*;

pub(super) fn dispatch_misc(cpu: &mut Cpu, dll: &str, name: &str, args: &[u32], _stack: u32) -> u32 {
    match (dll, name) {
        ("_inmm.dll", "timeSetEvent") => cpu.timers.set(args[0], args[2], args[3], args[4]),
        ("_inmm.dll", "timeKillEvent") => cpu.timers.kill(args[0]),
        ("rpcrt4.dll", "UuidToStringA") => cpu.mem.alloc_string("{00000000-0000-0000-0000-000000000000}"),
        ("_inmm.dll", "mciGetErrorStringA") => {
            if args[1] != 0 {
                cpu.mem.write_u8(args[1], 0);
            }
            0
        }
        ("_inmm.dll", "mciSendCommandA") => mci_send_command(cpu, args),
        ("_inmm.dll", "mciSendStringA") => {
            let command = cpu.mem.read_cstr(args[0], 256);
            if trace_wanted("music", "mci") {
                eprintln!("mci string: {command}");
            }
            if crate::music::is_cd_audio(&command) {
                crate::music::send_string(cpu, &command, args[1], args[2])
            } else {
                // The movie is not played: a `play` with `notify` is over at
                // once, and the window of the game hears the end of it the
                // way MCI tells it when a movie is over.
                if args[3] != 0 && command.starts_with("play ") && command.contains("notify") {
                    cpu.window.push(window::Message {
                        hwnd: args[3],
                        message: 0x03B9, // MM_MCINOTIFY.
                        wparam: 1,       // MCI_NOTIFY_SUCCESSFUL.
                        lparam: 0,
                    });
                }
                0
            }
        }
        _ => match ANSWERS
            .iter()
            .find(|(known, known_name, _)| *known == dll && *known_name == name)
        {
            Some((_, _, value)) => *value,
            None => panic!("missing import {dll}!{name}"),
        },
    }
}

/// Routes Win32 `mciSendCommandA` CD-audio calls (`MCI_OPEN`/`CLOSE`/`PLAY`/
/// `STOP`/`PAUSE`/`RESUME`) into `crate::music::send_string`.
fn mci_send_command(cpu: &mut Cpu, args: &[u32]) -> u32 {
    const MCI_OPEN: u32 = 0x0803;
    const MCI_CLOSE: u32 = 0x0804;
    const MCI_PLAY: u32 = 0x0806;
    const MCI_STOP: u32 = 0x0808;
    const MCI_PAUSE: u32 = 0x0809;
    const MCI_SET: u32 = 0x080D;
    const MCI_STATUS: u32 = 0x0814;
    const MCI_RESUME: u32 = 0x0855;
    const MCI_OPEN_TYPE: u32 = 0x2000;
    const MCI_OPEN_TYPE_ID: u32 = 0x1000;
    const MCI_DEVTYPE_CD_AUDIO: u32 = 516;
    const MCI_NOTIFY: u32 = 0x0001;
    const MCI_STATUS_ITEM: u32 = 0x0100;
    const CD_DEVICE_ID: u32 = 1;

    let (device_id, msg, flags, params) = (args[0], args[1], args[2], args[3]);
    match msg {
        MCI_OPEN if params != 0 => {
            let type_field = cpu.mem.read_u32(params + 8);
            let is_cd = if flags & MCI_OPEN_TYPE_ID != 0 {
                (type_field & 0xFFFF) == MCI_DEVTYPE_CD_AUDIO
            } else if flags & MCI_OPEN_TYPE != 0 && type_field != 0 {
                cpu.mem
                    .read_cstr(type_field, 64)
                    .eq_ignore_ascii_case("cdaudio")
            } else {
                false
            };
            if trace_wanted("music", "mci") {
                eprintln!("mci cmd: OPEN flags=0x{flags:X} is_cd={is_cd}");
            }
            if is_cd {
                cpu.mem.write_u32(params + 4, CD_DEVICE_ID);
                return crate::music::send_string(cpu, "open cdaudio", 0, 0);
            }
            0
        }
        MCI_SET if device_id == CD_DEVICE_ID => {
            if trace_wanted("music", "mci") {
                let format = if params != 0 { cpu.mem.read_u32(params + 8) } else { 0 };
                eprintln!("mci cmd: SET flags=0x{flags:X} time_format={format}");
            }
            crate::music::send_string(cpu, "set cdaudio", 0, 0)
        }
        MCI_STATUS if device_id == CD_DEVICE_ID && params != 0 => {
            let item = if flags & MCI_STATUS_ITEM != 0 {
                cpu.mem.read_u32(params + 8)
            } else {
                0
            };
            let value = crate::music::status_item(cpu, item);
            cpu.mem.write_u32(params + 4, value);
            if trace_wanted("music", "mci") {
                eprintln!("mci cmd: STATUS item={item} -> {value}");
            }
            0
        }
        MCI_PLAY if device_id == CD_DEVICE_ID => {
            let (command, hwnd) = mci_play_command(cpu, flags, params);
            if flags & MCI_NOTIFY != 0 {
                crate::music::set_notify_window(cpu, hwnd);
            }
            if trace_wanted("music", "mci") {
                eprintln!("mci cmd: {command} (hwnd=0x{hwnd:X})");
            }
            crate::music::send_string(cpu, &command, 0, 0)
        }
        MCI_STOP if device_id == CD_DEVICE_ID => crate::music::send_string(cpu, "stop cdaudio", 0, 0),
        MCI_PAUSE if device_id == CD_DEVICE_ID => crate::music::send_string(cpu, "pause cdaudio", 0, 0),
        MCI_RESUME if device_id == CD_DEVICE_ID => crate::music::send_string(cpu, "resume cdaudio", 0, 0),
        MCI_CLOSE if device_id == CD_DEVICE_ID => crate::music::send_string(cpu, "close cdaudio", 0, 0),
        _ => 0,
    }
}

fn mci_play_command(cpu: &Cpu, flags: u32, params: u32) -> (String, u32) {
    const MCI_NOTIFY: u32 = 0x0001;
    const MCI_FROM: u32 = 0x0004;
    const MCI_TO: u32 = 0x0008;
    let mut command = String::from("play cdaudio");
    let from = if params != 0 && flags & MCI_FROM != 0 {
        let value = cpu.mem.read_u32(params + 4) & 0xFF;
        command.push_str(&format!(" from {value}"));
        Some(value)
    } else {
        None
    };
    if params != 0 && flags & MCI_TO != 0 {
        // In Win32 MCI CD-audio ranges, `dwTo` marks the start of the
        // ending track (exclusive), so `from 7 to 8` plays track 7.
        let raw_to = cpu.mem.read_u32(params + 8) & 0xFF;
        let to = match from {
            Some(start) if raw_to > start => raw_to - 1,
            _ => raw_to,
        };
        command.push_str(&format!(" to {to}"));
    }
    let hwnd = if params != 0 && flags & MCI_NOTIFY != 0 {
        command.push_str(" notify");
        cpu.mem.read_u32(params)
    } else if params != 0 {
        cpu.mem.read_u32(params)
    } else {
        0
    };
    (command, hwnd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mci_send_command_opens_cdaudio_and_assigns_device_id() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let dev_type = cpu.mem.alloc_string("cdaudio");
        let params = cpu.mem.alloc(20);
        cpu.mem.write_u32(params + 4, 0);
        cpu.mem.write_u32(params + 8, dev_type);
        let res = dispatch(&mut cpu, "_inmm.dll", "mciSendCommandA", &[0, 0x0803, 0x2100, params], 0);
        assert_eq!(res, 0);
        assert_eq!(cpu.mem.read_u32(params + 4), 1);

        let status_params = cpu.mem.alloc(16);
        cpu.mem.write_u32(status_params + 8, 7); // MCI_STATUS_READY
        assert_eq!(
            dispatch(&mut cpu, "_inmm.dll", "mciSendCommandA", &[1, 0x0814, 0x0100, status_params], 0),
            0
        );
        assert_eq!(cpu.mem.read_u32(status_params + 4), 1);

        // Exclusive `dwTo`: `from 7 to 8 notify` maps to track 7 only and captures `dwCallback`.
        let play_params = cpu.mem.alloc(16);
        cpu.mem.write_u32(play_params, 0x0001_0001);
        cpu.mem.write_u32(play_params + 4, 7);
        cpu.mem.write_u32(play_params + 8, 8);
        let (cmd, hwnd) = mci_play_command(&cpu, 0x000D, play_params);
        assert_eq!(cmd, "play cdaudio from 7 to 7 notify");
        assert_eq!(hwnd, 0x0001_0001);
    }

    #[test]
    fn mci_play_notify_tells_the_window_that_the_movie_is_over() {
        // The movie is not played: the end of the playback is the
        // MM_MCINOTIFY message to the window the command gave.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let play = cpu.mem.alloc_string("play test window notify");
        let args = [play, 0, 0, 0x0001_0000];
        assert_eq!(dispatch(&mut cpu, "_inmm.dll", "mciSendStringA", &args, 0x0050_0000), 0);
        let message = cpu.window.take().expect("message");
        assert_eq!(message.hwnd, 0x0001_0000);
        assert_eq!(message.message, 0x03B9);
        assert_eq!(message.wparam, 1);
        assert_eq!(message.lparam, 0);
        // The commands before it do not notify.
        let open = cpu.mem.alloc_string("open AVIVideo!01_00_00.dat alias test");
        let args = [open, 0, 0, 0x0001_0000];
        assert_eq!(dispatch(&mut cpu, "_inmm.dll", "mciSendStringA", &args, 0x0050_0000), 0);
        assert!(cpu.window.take().is_none());
    }


}
