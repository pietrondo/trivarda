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
        ("_inmm.dll", "mciSendStringA") => {
            let command = cpu.mem.read_cstr(args[0], 256);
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

#[cfg(test)]
mod tests {
    use super::*;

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
