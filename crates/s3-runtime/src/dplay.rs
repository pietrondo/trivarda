//! DirectPlay: the multiplayer of the game, with no network.
//!
//! The game asks COM for the class of DirectPlay and for the one of its
//! lobby, and then it talks to the objects with the tables of COM. Here
//! the objects are built in the memory of the guest and every call works
//! and finds nobody to play with.

use crate::ddraw::{build_vtable, finish, pop_frame, query_interface, simple_method};
use crate::dplay_table::{DIRECTPLAYLOBBY_METHODS, DIRECTPLAY_METHODS};
use crate::Cpu;

/// The result of a call that worked.
const S_OK: u32 = 0;

/// The result of a call that looked for a message and found none:
/// `DPERR_NOMESSAGES` of `dplay.h`, the only one that says to the game
/// that there is nothing to read.
const DPERR_NOMESSAGES: u32 = 0x8877_00BE;

/// The size of the description of what DirectPlay can do.
const CAPS: u32 = 40;

/// The size of the settings of a connection, of the session in them and
/// of the name of the player: the layout of DirectX 3.
const CONNECTION: u32 = 28;
const SESSION: u32 = 68;
const NAME: u32 = 16;

/// Makes the object of DirectPlay, with its table of methods.
pub fn new_object(cpu: &mut Cpu) -> u32 {
    make_object(cpu, "dp", DIRECTPLAY_METHODS)
}

/// Makes the object of the lobby of DirectPlay.
pub fn new_lobby_object(cpu: &mut Cpu) -> u32 {
    make_object(cpu, "dpl", DIRECTPLAYLOBBY_METHODS)
}

/// Makes an object whose table points to the functions of the runtime.
fn make_object(cpu: &mut Cpu, kind: &str, methods: &[(&str, u32)]) -> u32 {
    let vtable = build_vtable(cpu, kind, methods);
    let object = cpu.mem.alloc(4);
    cpu.mem.write_u32(object, vtable);
    object
}

/// The methods of the object of DirectPlay.
pub fn dp_method(cpu: &mut Cpu, slot: u32) -> u32 {
    match slot {
        0 => query_interface(cpu),
        1 => references(cpu, 1),
        2 => references(cpu, 0),
        14 => get_caps(cpu),
        17 => get_message_count(cpu),
        25 => receive(cpu),
        35 => enum_connections(cpu),
        _ => simple_method(cpu, DIRECTPLAY_METHODS, slot),
    }
}

/// The methods of the object of the lobby of DirectPlay.
pub fn dpl_method(cpu: &mut Cpu, slot: u32) -> u32 {
    match slot {
        0 => query_interface(cpu),
        1 => references(cpu, 1),
        2 => references(cpu, 0),
        3 => connect(cpu),
        8 => get_connection_settings(cpu),
        _ => simple_method(cpu, DIRECTPLAYLOBBY_METHODS, slot),
    }
}

/// The settings of the connection the lobby gives to the game: a session
/// to play in and the name of the player, with nothing to connect to.
/// The game changes them and asks for them back.
fn get_connection_settings(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 4);
    let settings = args[2];
    let size = args[3];
    if settings != 0 && size != 0 && cpu.mem.read_u32(size) >= CONNECTION {
        let session = cpu.mem.alloc(SESSION);
        cpu.mem.write_u32(session, SESSION);
        let name = cpu.mem.alloc(NAME);
        let text = cpu.mem.alloc_string("Player");
        cpu.mem.write_u32(name, NAME);
        cpu.mem.write_u32(name + 4, 0);
        cpu.mem.write_u32(name + 8, text);
        cpu.mem.write_u32(name + 12, text);
        cpu.mem.write_u32(settings, CONNECTION);
        cpu.mem.write_u32(settings + 4, 0);
        cpu.mem.write_u32(settings + 8, session);
        cpu.mem.write_u32(settings + 12, name);
        cpu.mem.write_u32(settings + 16, 0);
        cpu.mem.write_u32(settings + 20, 0);
        cpu.mem.write_u32(settings + 24, 0);
        cpu.mem.write_u32(size, CONNECTION);
    }
    finish(cpu, S_OK, continuation)
}

/// Connects the game to DirectPlay: the lobby gives it the object to
/// play with, and there is nobody to play with.
fn connect(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 4);
    if args[2] != 0 {
        let object = new_object(cpu);
        cpu.mem.write_u32(args[2], object);
    }
    finish(cpu, S_OK, continuation)
}

/// How many objects point at this one.
fn references(cpu: &mut Cpu, count: u32) -> u32 {
    let (_, continuation) = pop_frame(cpu, 1);
    finish(cpu, count, continuation)
}

/// What DirectPlay can do: no address to play at.
fn get_caps(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    if args[1] != 0 {
        let caps = args[1];
        cpu.mem.write_u32(caps, CAPS);
        for offset in (4..CAPS).step_by(4) {
            cpu.mem.write_u32(caps + offset, 0);
        }
    }
    finish(cpu, S_OK, continuation)
}

/// The messages that wait to be read: there are none, and the game
/// must hear so in the place it gives, or it keeps asking for them.
fn get_message_count(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    if args[2] != 0 {
        cpu.mem.write_u32(args[2], 0);
    }
    finish(cpu, S_OK, continuation)
}

/// Looking for a message of the network: there is none, and the game
/// must hear so, or it reads garbage as a message of a player.
fn receive(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 6);
    finish(cpu, DPERR_NOMESSAGES, continuation)
}

/// The providers of a connection: there are none, so no callback is
/// called and the enumeration is complete.
fn enum_connections(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 5);
    finish(cpu, S_OK, continuation)
}
