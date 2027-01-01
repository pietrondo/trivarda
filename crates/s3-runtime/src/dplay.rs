//! DirectPlay: the multiplayer of the game, with no network.
//!
//! The game asks COM for the class of DirectPlay and for the one of its
//! lobby, and then it talks to the objects with the tables of COM. Here
//! the objects are built in the memory of the guest and every call works
//! and finds nobody to play with, but the game itself: the messages it
//! sends come back to it, as DirectPlay does for the players of the same
//! machine.

use std::collections::VecDeque;

use crate::ddraw::{
    build_vtable, call_back, finish, pop_frame, query_interface, simple_method,
};
use crate::dplay_table::{DIRECTPLAYLOBBY_METHODS, DIRECTPLAY_METHODS};
use crate::{Cpu, Reg};

#[path = "dplay_net.rs"]
mod dplay_net;
#[path = "dplay_session.rs"]
mod dplay_session;

/// The result of a call that worked.
const S_OK: u32 = 0;

/// The result of a call that looked for a message and found none:
/// `DPERR_NOMESSAGES` of `dplay.h`, the only one that says to the game
/// that there is nothing to read.
const DPERR_NOMESSAGES: u32 = 0x8877_00BE;

/// The number of the player the game creates: the only one in the
/// session, the game itself.
const PLAYER: u32 = 1;

/// The one who sends the messages that DirectPlay makes: there is no
/// player behind them, and the game sends them to its handlers of the
/// system.
const SYSTEM: u32 = 0;

/// `DPSYS_CREATEPLAYERORGROUP` of `dplay.h`: the message with which
/// DirectPlay says that a player has entered the session.
const CREATEPLAYERORGROUP: u32 = 3;

/// `DPPLAYERTYPE_PLAYER` of `dplay.h`: the one who entered is a player
/// and not a group.
const PLAYERTYPE: u32 = 1;

/// The size of the name of a player: `DPNAME` of DirectX 3.
const PLAYER_NAME: u32 = 16;

/// The size of that message: `DPMSG_CREATEPLAYERORGROUP` of DirectX 3.
const CREATEPLAYERORGROUP_SIZE: usize = 48;

/// The longest message that is kept: a longer one is not a message of
/// the game.
const LONGEST: u32 = 0x10000;

/// The size of the description of what DirectPlay can do.
const CAPS: u32 = 40;

/// A standalone launch has no DirectPlay lobby session.
const DPERR_NOTLOBBIED: u32 = 0x8877_042E;

/// A player of the session.
#[derive(Clone)]
pub(super) struct Player {
    pub id: u32,
    pub name: String,
    pub data: Vec<u8>,
}

/// The messages of the network that wait to be read, in the order they
/// were sent. With every message, the one who sent it: the system, for
/// the ones that DirectPlay makes, or the player.
pub struct Dplay {
    queue: VecDeque<(u32, Vec<u8>)>,
    players: Vec<Player>,
    net: Option<dplay_net::Net>,
    sessions: dplay_net::Sessions,
    session: Option<dplay_net::SessionInfo>,
    local_id: u32,
}

impl Dplay {
    pub fn new() -> Self {
        Self {
            queue: VecDeque::new(),
            players: Vec::new(),
            net: None,
            sessions: dplay_net::Sessions::default(),
            session: None,
            local_id: PLAYER,
        }
    }

    /// Puts a message at the end of those that wait.
    fn push(&mut self, from: u32, message: Vec<u8>) {
        self.queue.push_back((from, message));
    }

    /// Takes the first message that waits, if there is one.
    fn pop(&mut self) -> Option<(u32, Vec<u8>)> {
        self.queue.pop_front()
    }
}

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
    if let Some((name, _)) = DIRECTPLAY_METHODS.get(slot as usize) {
        if crate::win32::trace_wanted("dplay", name) {
            let stack = cpu.r(Reg::Esp);
            let mut line = format!("dplay IDirectPlay::{name} t{} args", cpu.thread_id);
            for index in 0..6u32 {
                line.push_str(&format!(" {:X}", cpu.mem.read_u32(stack + 4 * (index + 1))));
            }
            eprintln!("{line}");
        }
    }
    match slot {
        0 => query_interface(cpu),
        1 => references(cpu, 1),
        2 => references(cpu, 0),
        4 => dplay_session::close(cpu),
        6 => create_player(cpu),
        9 => dplay_session::destroy_player(cpu),
        12 => dplay_session::enum_players(cpu),
        13 => dplay_session::enum_sessions(cpu),
        14 => get_caps(cpu),
        17 => get_message_count(cpu),
        20 => get_player_data(cpu),
        21 => dplay_session::get_player_name(cpu),
        22 => dplay_session::get_session_desc(cpu),
        24 => dplay_session::open(cpu),
        25 => receive(cpu),
        26 => send(cpu),
        29 => dplay_session::set_player_data(cpu),
        31 => dplay_session::set_session_desc(cpu),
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

/// Reports that the game was not started by a DirectPlay lobby.
/// Neither the caller's buffer nor its length is modified.
fn get_connection_settings(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 4);
    finish(cpu, DPERR_NOTLOBBIED, continuation)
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

/// What DirectPlay can do.
fn get_caps(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    if args[1] != 0 {
        let caps = args[1];
        for (offset, value) in [
            (0, CAPS),
            (4, 0),
            (8, LONGEST),
            (12, 0),
            (16, 8),
            (20, 0),
            (24, 0),
            (28, 1),
            (32, 0),
            (36, 1000),
        ] {
            cpu.mem.write_u32(caps + offset, value);
        }
    }
    finish(cpu, S_OK, continuation)
}

/// Reads the name out of a DPNAME structure.
fn player_name(cpu: &Cpu, pointer: u32) -> String {
    if pointer == 0 {
        return "Player".to_string();
    }
    let name_pointer = cpu.mem.read_u32(pointer + 8);
    if name_pointer == 0 {
        "Player".to_string()
    } else {
        cpu.mem.read_cstr(name_pointer, 64)
    }
}

/// A player enters the session: DirectPlay gives it a number, and says
/// with a system message that it is there.
fn create_player(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 7);
    let id = cpu.dplay.local_id;
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], id);
    }
    let name = player_name(cpu, args[2]);
    let data = if args[4] != 0 && args[5] > 0 {
        cpu.mem.read_bytes(args[4], args[5].min(1024) as usize)
    } else {
        Vec::new()
    };
    let player = Player {
        id,
        name: name.clone(),
        data,
    };
    cpu.dplay.players.push(player.clone());
    dplay_session::created(cpu, &player);
    let current = cpu.dplay.players.len() as u32;
    let message = dplay_session::player_message(
        cpu,
        player.id,
        &player.name,
        &player.data,
        current,
    );
    cpu.dplay.push(SYSTEM, message);
    finish(cpu, S_OK, continuation)
}

/// Gives the data a player carries.
fn get_player_data(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 5);
    dplay_session::pump(cpu);
    let Some(player) = cpu.dplay.players.iter().find(|player| player.id == args[1]) else {
        return finish(cpu, DPERR_INVALIDPLAYER, continuation);
    };
    let data = player.data.clone();
    let size_at = args[3];
    let room = if size_at != 0 {
        cpu.mem.read_u32(size_at)
    } else {
        0
    };
    if size_at != 0 {
        cpu.mem.write_u32(size_at, data.len() as u32);
    }
    if args[2] != 0 && room >= data.len() as u32 {
        cpu.mem.write_bytes(args[2], &data);
        return finish(cpu, S_OK, continuation);
    }
    finish(cpu, DPERR_BUFFERTOOSMALL, continuation)
}

/// How many messages wait to be read: the game asks before it reads one.
fn get_message_count(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    dplay_session::pump(cpu);
    if args[2] != 0 {
        cpu.mem.write_u32(args[2], cpu.dplay.queue.len() as u32);
    }
    finish(cpu, S_OK, continuation)
}

/// A message goes out to the other players and waits for the local one.
fn send(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 6);
    let data = args[4];
    let size = args[5];
    if data != 0 && size > 0 && size <= LONGEST {
        let message = cpu.mem.read_bytes(data, size as usize);
        let from = args[1];
        let to = args[2];
        let loop_back = cpu.dplay.net.is_none() || to == 0 || to == cpu.dplay.local_id;
        dplay_session::sent(cpu, from, to, &message, loop_back);
    }
    finish(cpu, S_OK, continuation)
}

/// Looking for a message of the network: the first one that waits, when
/// it fits in the place the game gives; nothing otherwise. The game
/// reads the one who sent it and to whom, and the size it took.
///
/// shortcut: `DPRECEIVE_PEEK` is not honoured and the message is always
/// taken, add it when the game peeks.
fn receive(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 6);
    dplay_session::pump(cpu);
    let buffer = args[4];
    let size = args[5];
    let room = if size != 0 { cpu.mem.read_u32(size) } else { 0 };
    let fits = buffer != 0
        && cpu
            .dplay
            .queue
            .front()
            .map(|(_, message)| message.len() as u32 <= room)
            .unwrap_or(false);
    if !fits {
        return finish(cpu, DPERR_NOMESSAGES, continuation);
    }
    if let Some((from, message)) = cpu.dplay.pop() {
        cpu.mem.write_bytes(buffer, &message);
        if size != 0 {
            cpu.mem.write_u32(size, message.len() as u32);
        }
        if args[1] != 0 {
            cpu.mem.write_u32(args[1], from);
        }
        if args[2] != 0 {
            cpu.mem.write_u32(args[2], cpu.dplay.local_id);
        }
    }
    finish(cpu, S_OK, continuation)
}

/// A player id does not exist.
const DPERR_INVALIDPLAYER: u32 = 0x8877_0096;
/// The buffer of the caller is too small.
const DPERR_BUFFERTOOSMALL: u32 = 0x8877_001E;

/// The GUID of the TCP/IP service provider of DirectPlay.
const DPSPGUID_TCPIP: [u8; 16] = [
    0xE0, 0x5E, 0xE9, 0x36, 0x77, 0x85, 0xCF, 0x11, 0x96, 0x0C, 0x00, 0x80, 0xC7, 0x53, 0x4E, 0x82,
];

/// The providers of a connection: the TCP/IP provider of DirectPlay.
fn enum_connections(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 5);
    let callback = args[2];
    if callback != 0 {
        let guid = cpu.mem.alloc(16);
        cpu.mem.write_bytes(guid, &DPSPGUID_TCPIP);
        let name = cpu.mem.alloc_string("TCP/IP");
        let dpname = cpu.mem.alloc(16);
        cpu.mem.write_u32(dpname, 16);
        cpu.mem.write_u32(dpname + 4, 0);
        cpu.mem.write_u32(dpname + 8, name);
        cpu.mem.write_u32(dpname + 12, name);
        // DPCONNECTION_DIRECTPLAY = 0x1.
        call_back(cpu, callback, &[guid, 0, 0, dpname, 1, args[3]]);
    }
    finish(cpu, S_OK, continuation)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Reg;

    /// A guest with the object of DirectPlay made and a stack of its own.
    fn guest() -> (Cpu, u32) {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let object = new_object(&mut cpu);
        cpu.sr(Reg::Esp, 0x0050_0000);
        (cpu, object)
    }

    /// Calls a method of the object with the arguments given, and gives
    /// back what the method left in EAX.
    fn call(cpu: &mut Cpu, slot: u32, args: &[u32]) -> u32 {
        for arg in args.iter().rev() {
            cpu.push_u32(*arg);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(dp_method(cpu, slot), 0x0040_0001);
        cpu.r(Reg::Eax)
    }

    #[test]
    fn the_player_the_game_creates_comes_back_in_a_system_message() {
        let (mut cpu, object) = guest();
        let player = 0x0041_0000;
        let count = 0x0041_0004;
        let from = 0x0041_0008;
        let to = 0x0041_000c;
        let size = 0x0041_0010;
        let buffer = 0x0041_0100;
        cpu.mem.write_u32(size, 1024);
        // Nothing waits before the game creates its player.
        assert_eq!(call(&mut cpu, 17, &[object, 0, count]), S_OK);
        assert_eq!(cpu.mem.read_u32(count), 0);
        assert_eq!(call(&mut cpu, 6, &[object, player, 0, 0, 0, 0, 0]), S_OK);
        assert_eq!(cpu.mem.read_u32(player), PLAYER);
        // The message of the player that entered the session waits, and
        // it is a player who says the game is in the session.
        assert_eq!(call(&mut cpu, 17, &[object, 0, count]), S_OK);
        assert_eq!(cpu.mem.read_u32(count), 1);
        let args = [object, from, to, 1, buffer, size];
        assert_eq!(call(&mut cpu, 25, &args), S_OK);
        assert_eq!(cpu.mem.read_u32(buffer), CREATEPLAYERORGROUP);
        assert_eq!(cpu.mem.read_u32(buffer + 4), PLAYERTYPE);
        assert_eq!(cpu.mem.read_u32(buffer + 8), PLAYER);
        assert_eq!(cpu.mem.read_u32(buffer + 12), 1);
        // The system says it, and the game hears it in its handlers of
        // the system: that is where the message of a new player goes.
        assert_eq!(cpu.mem.read_u32(from), SYSTEM);
        assert_eq!(cpu.mem.read_u32(to), PLAYER);
        assert_eq!(cpu.mem.read_u32(size), CREATEPLAYERORGROUP_SIZE as u32);
        assert_eq!(call(&mut cpu, 17, &[object, 0, count]), S_OK);
        assert_eq!(cpu.mem.read_u32(count), 0);
        // And when it is gone there is nothing to read.
        assert_eq!(call(&mut cpu, 25, &args), DPERR_NOMESSAGES);
    }

    #[test]
    fn a_message_the_game_sends_waits_in_the_order_it_was_sent() {
        let (mut cpu, object) = guest();
        let count = 0x0041_0004;
        let from = 0x0041_0008;
        let to = 0x0041_000c;
        let size = 0x0041_0010;
        let buffer = 0x0041_0100;
        let first = 0x0041_0000;
        let second = 0x0041_0020;
        cpu.mem.write_bytes(first, &[0x14, 0, 0, 0, 7, 0, 0, 0]);
        cpu.mem.write_bytes(second, &[0x1a, 0, 0, 0, 9, 0, 0, 0]);
        assert_eq!(call(&mut cpu, 26, &[object, 1, 1, 1, first, 8]), S_OK);
        assert_eq!(call(&mut cpu, 26, &[object, 1, 2, 1, second, 8]), S_OK);
        assert_eq!(call(&mut cpu, 17, &[object, 0, count]), S_OK);
        assert_eq!(cpu.mem.read_u32(count), 2);
        let args = [object, from, to, 1, buffer, size];
        cpu.mem.write_u32(size, 1024);
        assert_eq!(call(&mut cpu, 25, &args), S_OK);
        assert_eq!(cpu.mem.read_bytes(buffer, 8), vec![0x14, 0, 0, 0, 7, 0, 0, 0]);
        assert_eq!(cpu.mem.read_u32(from), PLAYER);
        assert_eq!(cpu.mem.read_u32(size), 8);
        cpu.mem.write_u32(size, 1024);
        assert_eq!(call(&mut cpu, 25, &args), S_OK);
        assert_eq!(cpu.mem.read_bytes(buffer, 8), vec![0x1a, 0, 0, 0, 9, 0, 0, 0]);
        assert_eq!(call(&mut cpu, 17, &[object, 0, count]), S_OK);
        assert_eq!(cpu.mem.read_u32(count), 0);
    }

    #[test]
    fn a_message_bigger_than_the_place_of_the_game_waits() {
        let (mut cpu, object) = guest();
        let count = 0x0041_0004;
        let from = 0x0041_0008;
        let to = 0x0041_000c;
        let size = 0x0041_0010;
        let buffer = 0x0041_0100;
        let data = 0x0041_0000;
        cpu.mem.write_bytes(data, &[0x14, 0, 0, 0]);
        assert_eq!(call(&mut cpu, 26, &[object, 1, 1, 1, data, 4]), S_OK);
        cpu.mem.write_u32(size, 2);
        let args = [object, from, to, 1, buffer, size];
        assert_eq!(call(&mut cpu, 25, &args), DPERR_NOMESSAGES);
        // And the message is still there for when it has room.
        assert_eq!(call(&mut cpu, 17, &[object, 0, count]), S_OK);
        assert_eq!(cpu.mem.read_u32(count), 1);
        cpu.mem.write_u32(size, 1024);
        assert_eq!(call(&mut cpu, 25, &args), S_OK);
        assert_eq!(cpu.mem.read_bytes(buffer, 4), vec![0x14, 0, 0, 0]);
    }
}
