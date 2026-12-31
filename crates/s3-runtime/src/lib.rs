//! Guest state for the translated Settlers 3 code.
//!
//! The recompiler turns the game's x86 into Rust. Everything the generated
//! code needs from the platform lives here: the registers, the flags, the
//! flat guest memory and the Win32 calls the game makes.

mod cpu;
mod cpu_alu;
mod cpu_flags;
mod history;
mod memory;
mod symbols;

pub mod audio;
pub mod bench;
pub mod ddraw;
pub mod ddraw_table;
pub mod dinput;
pub mod dinput_table;
pub mod dplay;
pub mod dplay_table;
pub mod dsound;
pub mod dsound_table;
pub mod font;
#[cfg(windows)]
mod font_gdi;
mod font_bitmap;
pub mod gfx_text;
pub mod fpu;
pub mod frame_shm;
pub mod music;
pub mod registry;
pub mod seh;
pub mod threads;
pub mod timers;
pub mod win32;
pub mod window;

pub use cpu::Cpu;
pub use history::{history, set_eip, set_ip, CURRENT_EIP, CURRENT_ESP, CURRENT_REGS, SCRATCH};
pub use memory::{Find, Found, Memory};
pub use symbols::{call_back, call_guest, register_symbol, run_guest, set_guest_run, symbol};

#[cfg(test)]
pub(crate) use symbols::GUEST_RUN_LOCK;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reg {
    Eax,
    Ecx,
    Edx,
    Ebx,
    Esp,
    Ebp,
    Esi,
    Edi,
}

impl Reg {
    #[inline]
    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Flags {
    pub cf: bool,
    pub pf: bool,
    pub af: bool,
    pub zf: bool,
    pub sf: bool,
    pub tf: bool,
    pub intf: bool,
    pub df: bool,
    pub of: bool,
}

fn parity(value: u32) -> bool {
    (value as u8).count_ones() % 2 == 0
}

/// The bits an operation of this size keeps.
fn mask(size: u8) -> u32 {
    match size {
        1 => 0xff,
        2 => 0xffff,
        _ => 0xffff_ffff,
    }
}

/// The bit that holds the sign for this size.
fn sign_bit(size: u8) -> u32 {
    1u32 << (size as u32 * 8 - 1)
}

/// Where a translated block goes next.
#[derive(Clone, Copy, Debug)]
pub enum Flow {
    /// The next block to run.
    Next(u32),
    /// The address the guest returns to.
    Return(u32),
    /// An exception has been taken: the game goes on where the handler
    /// of it says.
    Redirect,
}

/// The language the game speaks, as the launcher asked for it.
///
/// Returns `true` when an environment variable is set to `"1"`, `"true"`, or `"yes"`.
pub fn env_flag(name: &str) -> bool {
    let raw = std::env::var(name).unwrap_or_default();
    matches!(raw.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes")
}

/// The launcher gives it with TRIVARDA_GAME_LANGUAGE; without it the
/// game speaks English, the language of the copy of GOG.
pub fn game_language() -> &'static str {
    static LANGUAGE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    LANGUAGE.get_or_init(|| {
        let asked = std::env::var("TRIVARDA_GAME_LANGUAGE").unwrap_or_default();
        crate::registry::language_code(&asked).to_string()
    })
}

/// How fast the time of the game goes, as the launcher asked for it.
///
/// Zero means that the launcher has not asked yet: the time goes as it
/// goes in the game of 1999, once.
static GAME_SPEED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// How fast the time of the game goes, as the launcher asked for it.
///
/// The launcher gives it with TRIVARDA_GAME_SPEED; without it the time
/// goes as it goes in the game of 1999: once. The launcher can change it
/// while the game runs, with the line "s" of the input file.
pub fn game_speed() -> u32 {
    let asked = GAME_SPEED.load(std::sync::atomic::Ordering::Relaxed);
    if asked != 0 {
        return asked;
    }
    let speed = std::env::var("TRIVARDA_GAME_SPEED")
        .ok()
        .and_then(|asked| asked.trim().parse::<u32>().ok())
        .map(|speed| speed.clamp(1, 5))
        .unwrap_or(1);
    GAME_SPEED.store(speed, std::sync::atomic::Ordering::Relaxed);
    speed
}

/// Sets how fast the time of the game goes.
///
/// The player changes the speed while the game runs: the time of the game
/// answers at once.
pub fn set_game_speed(speed: u32) {
    GAME_SPEED.store(speed.clamp(1, 5), std::sync::atomic::Ordering::Relaxed);
}

/// The folder where the launcher keeps the data of the game.
///
/// The launcher of the player gives its own folder with RECOMPLAUNCHER_DATA;
/// our launcher gives the same folder with RECOMP_DATA_DIR.
pub fn data_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("RECOMP_DATA_DIR")
        .or_else(|| std::env::var_os("RECOMPLAUNCHER_DATA"))
        .map(std::path::PathBuf::from)
}

/// The functions the game can ask for at run time, by name.
///
/// The translated program registers them when it starts: the game asks
/// for them with GetProcAddress, and the answer is the address of a
/// function of the guest.
/// Stops the game where the recompiler did not get it right yet.
pub fn unsupported(addr: u32) -> ! {
    panic!("unsupported instruction at 0x{addr:08X}");
}

/// Stops the game when it asks for more memory than there is, and
/// says who asked and how it got there.
pub fn no_room(cpu: &Cpu, size: u32, who: &str) -> ! {
    let mut chain = Vec::new();
    for step in 0..8 {
        let value = cpu.mem.read_u32(cpu.r(Reg::Esp) + 4 * step);
        chain.push(format!("0x{value:08X}"));
    }
    panic!(
        "{who} asks {size} bytes, room left {}; stack: {}",
        cpu.mem.room(),
        chain.join(", ")
    );
}

/// Stops the game and says how it got there: the stack holds the
/// addresses the guest returns to, the nearest one first.
pub fn unsupported_at(cpu: &Cpu, addr: u32) -> ! {
    let mut chain = Vec::new();
    for step in 0..8 {
        let value = cpu.mem.read_u32(cpu.r(Reg::Esp) + 4 * step);
        chain.push(format!("0x{value:08X}"));
    }
    panic!(
        "unsupported instruction at 0x{addr:08X}, stack: {}, last: {}",
        chain.join(", "),
        history()
    );
}
#[cfg(test)]
mod tests {
    use super::*;

    fn cpu() -> Cpu {
        Cpu::new(0x0040_0000, 0x0100_0000)
    }

    #[test]
    fn the_speed_of_the_game_answers_the_launcher_while_it_runs() {
        // The player changes the speed in the panel of the options: the
        // time of the game answers at once.
        set_game_speed(3);
        assert_eq!(game_speed(), 3);
        set_game_speed(5);
        assert_eq!(game_speed(), 5);
        set_game_speed(1);
        assert_eq!(game_speed(), 1);
    }

    #[test]
    fn a_buffer_of_sound_gives_the_game_the_place_to_write_its_samples() {
        // The game makes a buffer of sound and asks where to write its
        // samples: the object and the place are there, and no sound is
        // heard.
        let mut cpu = cpu();
        register_symbol("sb:11", 0x7FFF_0002);
        cpu.sr(Reg::Esp, 0x0050_0000);
        let desc = 0x0041_0000;
        cpu.mem.write_u32(desc + 8, 100);
        let out = 0x0041_0100;
        // CreateSoundBuffer(this, desc, &buffer, 0)
        for value in [0u32, out, desc, 0x0041_0200] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(dsound::ds_method(&mut cpu, 3), 0x0040_0001);
        let object = cpu.mem.read_u32(out);
        assert_ne!(object, 0);
        let vtable = cpu.mem.read_u32(object);
        assert_eq!(cpu.mem.read_u32(vtable + 11 * 4), 0x7FFF_0002);
        // Lock(this, 0, 100, &place, &size, 0, 0, 0)
        for value in [0u32, 0, 0, 0x0041_0118, 0x0041_0120, 100, 0, object] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0002);
        assert_eq!(dsound::buffer_method(&mut cpu, 11), 0x0040_0002);
        assert_ne!(cpu.mem.read_u32(0x0041_0120), 0);
        assert_eq!(cpu.mem.read_u32(0x0041_0118), 100);
    }


    #[test]
    fn the_object_of_directplay_answers_its_methods() {
        // The game makes the object of DirectPlay and asks which
        // connections there are: there are none, and the call works.
        let mut cpu = cpu();
        register_symbol("dp:2", 0x7FFF_0003);
        register_symbol("dp:35", 0x7FFF_0004);
        let object = dplay::new_object(&mut cpu);
        let vtable = cpu.mem.read_u32(object);
        assert_eq!(cpu.mem.read_u32(vtable + 2 * 4), 0x7FFF_0003);
        assert_eq!(cpu.mem.read_u32(vtable + 35 * 4), 0x7FFF_0004);
        cpu.sr(Reg::Esp, 0x0050_0000);
        // EnumConnections(this, 0, 0, 0, 0)
        for value in [0u32, 0, 0, 0, object] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(dplay::dp_method(&mut cpu, 35), 0x0040_0001);
        assert_eq!(cpu.r(Reg::Eax), 0);
    }

    #[test]
    fn the_network_of_directplay_has_no_message_to_give() {
        // The game asks DirectPlay for a message: there is none, and
        // the answer is the one of Windows, or the game takes the
        // buffer for a message of an unknown player and asks again.
        let mut cpu = cpu();
        register_symbol("dp:25", 0x7FFF_0006);
        let object = dplay::new_object(&mut cpu);
        let vtable = cpu.mem.read_u32(object);
        assert_eq!(cpu.mem.read_u32(vtable + 25 * 4), 0x7FFF_0006);
        cpu.sr(Reg::Esp, 0x0050_0000);
        // Receive(this, &from, &to, 0, data, &size)
        for value in [0u32, 0, 0, 0, 0x0041_0000, 0x0041_0100, object] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(dplay::dp_method(&mut cpu, 25), 0x0040_0001);
        assert_eq!(cpu.r(Reg::Eax), 0x8877_00BE);
    }

    #[test]
    fn the_network_of_directplay_says_that_no_message_waits() {
        // The game asks how many messages wait: the answer is written in
        // the place it gives, or the game reads the stack around it and
        // asks for messages for ever.
        let mut cpu = cpu();
        let object = dplay::new_object(&mut cpu);
        cpu.sr(Reg::Esp, 0x0050_0000);
        let count = 0x0041_0000;
        cpu.mem.write_u32(count, 0xDEAD_BEEF);
        // GetMessageCount(this, 0, &count)
        for value in [count, 0, object] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(dplay::dp_method(&mut cpu, 17), 0x0040_0001);
        assert_eq!(cpu.r(Reg::Eax), 0);
        assert_eq!(cpu.mem.read_u32(count), 0);
    }

    #[test]
    fn directplay_reports_that_a_standalone_game_has_no_lobby_settings() {
        let mut cpu = cpu();
        let lobby = dplay::new_lobby_object(&mut cpu);
        let stack = 0x0050_0000;
        let settings = 0x0041_0000;
        let size = 0x0041_1000;
        for (buffer, room) in [(settings, 1024), (0, 0)] {
            cpu.sr(Reg::Esp, stack);
            cpu.mem.write_u32(settings, 0xDEAD_BEEF);
            cpu.mem.write_u32(size, room);
            // GetConnectionSettings(this, current application, buffer, &size).
            for value in [size, buffer, 0, lobby] {
                cpu.push_u32(value);
            }
            cpu.push_u32(0x0040_0001);
            assert_eq!(dplay::dpl_method(&mut cpu, 8), 0x0040_0001);
            assert_eq!(cpu.r(Reg::Eax), 0x8877_042E);
            assert_eq!(cpu.r(Reg::Esp), stack);
            assert_eq!(cpu.mem.read_u32(settings), 0xDEAD_BEEF);
            assert_eq!(cpu.mem.read_u32(size), room);
        }
    }

    #[test]
    fn the_lobby_of_directplay_hands_the_game_the_object_to_play_with() {
        // The lobby connects the game to DirectPlay: the interface it
        // gives back is an object whose table answers the calls.
        let mut cpu = cpu();
        register_symbol("dp:3", 0x7FFF_0011);
        let lobby = dplay::new_lobby_object(&mut cpu);
        cpu.sr(Reg::Esp, 0x0050_0000);
        let out = 0x0041_0000;
        // Connect(this, 0, &object, 0)
        for value in [0u32, out, 0, lobby] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(dplay::dpl_method(&mut cpu, 3), 0x0040_0001);
        assert_eq!(cpu.r(Reg::Eax), 0);
        let object = cpu.mem.read_u32(out);
        assert_ne!(object, 0);
        let vtable = cpu.mem.read_u32(object);
        assert_eq!(cpu.mem.read_u32(vtable + 3 * 4), 0x7FFF_0011);
    }


    #[test]
    fn the_device_of_directinput_says_that_nothing_was_pressed() {
        // The game makes the object of DirectInput and the device of the
        // mouse: there is no mouse, and every call works anyway.
        let mut cpu = cpu();
        register_symbol("di:3", 0x7FFF_0005);
        register_symbol("didev:10", 0x7FFF_0006);
        cpu.sr(Reg::Esp, 0x0050_0000);
        let out = 0x0041_0000;
        // DirectInputCreateA(hinst, version, &object, 0)
        for value in [0u32, out, 0x300, 0x0041_0200] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(dinput::direct_input_create(&mut cpu), 0x0040_0001);
        let object = cpu.mem.read_u32(out);
        assert_ne!(object, 0);
        let vtable = cpu.mem.read_u32(object);
        assert_eq!(cpu.mem.read_u32(vtable + 3 * 4), 0x7FFF_0005);
        // CreateDevice(this, &guid, &device, 0)
        let dev = 0x0041_0100;
        for value in [0u32, dev, 0x0041_0210, object] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0002);
        assert_eq!(dinput::di_method(&mut cpu, 3), 0x0040_0002);
        let device = cpu.mem.read_u32(dev);
        assert_ne!(device, 0);
        let table = cpu.mem.read_u32(device);
        assert_eq!(cpu.mem.read_u32(table + 10 * 4), 0x7FFF_0006);
        // GetDeviceData(this, 16, events, &count, 0)
        let count = 0x0041_0120;
        cpu.mem.write_u32(count, 7);
        for value in [0u32, count, 0x0041_0140, 16, device] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0003);
        assert_eq!(dinput::device_method(&mut cpu, 10), 0x0040_0003);
        assert_eq!(cpu.mem.read_u32(count), 0);
    }

    #[test]
    fn the_mouse_of_directinput_reports_its_movements() {
        // The game reads the mouse through the buffered device: the X and Y
        // movements since the last read, as DIDEVICEOBJECTDATA of 16 bytes.
        let mut cpu = cpu();
        register_symbol("di:3", 0x7FFF_0005);
        register_symbol("didev:10", 0x7FFF_0006);
        cpu.sr(Reg::Esp, 0x0050_0000);
        let out = 0x0041_0000;
        for value in [0u32, out, 0x300, 0x0041_0200] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        dinput::direct_input_create(&mut cpu);
        let object = cpu.mem.read_u32(out);
        let dev = 0x0041_0100;
        for value in [0u32, dev, 0x0041_0210, object] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0002);
        dinput::di_method(&mut cpu, 3);
        let device = cpu.mem.read_u32(dev);
        // The mouse starts at (320, 240): this move is +10 on both axes.
        cpu.window.move_mouse(330, 250);
        let events = 0x0041_0140;
        let count = 0x0041_0120;
        // The peek of the game: no buffer, -1 as count, DIGDD_PEEK.
        cpu.mem.write_u32(count, 0xffff_ffff);
        for value in [1u32, count, 0, 16, device] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0004);
        assert_eq!(dinput::device_method(&mut cpu, 10), 0x0040_0004);
        assert_eq!(cpu.mem.read_u32(count), 2);
        // The read takes the two events away: X at dwOfs 0, Y at dwOfs 4.
        cpu.mem.write_u32(count, 2);
        for value in [0u32, count, events, 16, device] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0005);
        assert_eq!(dinput::device_method(&mut cpu, 10), 0x0040_0005);
        assert_eq!(cpu.mem.read_u32(count), 2);
        assert_eq!(cpu.mem.read_u32(events), 0);
        assert_eq!(cpu.mem.read_u32(events + 4), 10);
        assert_eq!(cpu.mem.read_u32(events + 16), 4);
        assert_eq!(cpu.mem.read_u32(events + 20), 10);
        cpu.mem.write_u32(count, 2);
        for value in [0u32, count, events, 16, device] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0006);
        assert_eq!(dinput::device_method(&mut cpu, 10), 0x0040_0006);
        assert_eq!(cpu.mem.read_u32(count), 0);
    }


    #[test]
    fn the_window_keeps_what_the_game_puts_in_it() {
        // The game puts a value with its window and finds it again: this
        // is how its window procedure knows which object it belongs to.
        let mut cpu = cpu();
        let window = cpu.window.create_window("S3");
        assert_eq!(cpu.window.get_long(window), 0);
        assert_eq!(cpu.window.set_long(window, 0x0041_0000), 0);
        assert_eq!(cpu.window.get_long(window), 0x0041_0000);
        assert_eq!(cpu.window.set_long(window, 0x0041_0100), 0x0041_0000);
    }


    #[test]
    fn the_stack_of_the_numbers_keeps_its_order() {
        let mut cpu = cpu();
        cpu.fpu.push(1.0);
        cpu.fpu.push(2.0);
        assert_eq!(cpu.fpu.st(0), 2.0);
        assert_eq!(cpu.fpu.st(1), 1.0);
        assert_eq!(cpu.fpu.pop(), 2.0);
        assert_eq!(cpu.fpu.st(0), 1.0);
        cpu.fpu.set(1, 9.0);
        assert_eq!(cpu.fpu.st(1), 9.0);
    }


}
