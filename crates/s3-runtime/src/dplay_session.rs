//! The calls of the session of DirectPlay that the game makes.

use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use crate::ddraw::{call_back, finish, pop_frame};
use crate::{Cpu, Reg};

use super::dplay_net::{
    create_host, get_bytes, get_u32, join, random_guid, Advert, NetEvent, SessionInfo, ANNOUNCE,
    DISCOVER, UDP_PORT,
};
use super::{
    Player, CREATEPLAYERORGROUP, CREATEPLAYERORGROUP_SIZE, DPERR_BUFFERTOOSMALL,
    DPERR_INVALIDPLAYER, PLAYERTYPE, PLAYER_NAME, S_OK, SYSTEM,
};

const DPERR_NOSESSIONS: u32 = 0x8877_00DC;
const DPERR_CANTCREATESESSION: u32 = 0x8877_0046;
const DPERR_INVALIDOBJECT: u32 = 0x8877_0082;
const DPERR_INVALIDPASSWORD: u32 = 0x8877_0154;
const DPSESSIONDESC2_SIZE: u32 = 80;
const DPOPEN_JOIN: u32 = 1;
const DPOPEN_CREATE: u32 = 2;

pub(super) fn player_message(
    cpu: &mut Cpu,
    id: u32,
    name: &str,
    data: &[u8],
    current: u32,
) -> Vec<u8> {
    let name_pointer = cpu.mem.alloc_string(name);
    let data_pointer = if data.is_empty() {
        0
    } else {
        let pointer = cpu.mem.alloc(data.len() as u32);
        cpu.mem.write_bytes(pointer, data);
        pointer
    };
    let mut message = vec![0u8; CREATEPLAYERORGROUP_SIZE];
    message[0..4].copy_from_slice(&CREATEPLAYERORGROUP.to_le_bytes());
    message[4..8].copy_from_slice(&PLAYERTYPE.to_le_bytes());
    message[8..12].copy_from_slice(&id.to_le_bytes());
    message[12..16].copy_from_slice(&current.to_le_bytes());
    message[16..20].copy_from_slice(&data_pointer.to_le_bytes());
    message[20..24].copy_from_slice(&(data.len() as u32).to_le_bytes());
    message[24..28].copy_from_slice(&PLAYER_NAME.to_le_bytes());
    message[28..32].copy_from_slice(&0u32.to_le_bytes());
    message[32..36].copy_from_slice(&name_pointer.to_le_bytes());
    message[36..40].copy_from_slice(&name_pointer.to_le_bytes());
    message
}

fn destroy_message(cpu: &mut Cpu, id: u32, name: &str) -> Vec<u8> {
    let name_pointer = cpu.mem.alloc_string(name);
    let mut message = vec![0u8; 52];
    message[0..4].copy_from_slice(&5u32.to_le_bytes());
    message[4..8].copy_from_slice(&PLAYERTYPE.to_le_bytes());
    message[8..12].copy_from_slice(&id.to_le_bytes());
    message[28..32].copy_from_slice(&PLAYER_NAME.to_le_bytes());
    message[36..40].copy_from_slice(&name_pointer.to_le_bytes());
    message[40..44].copy_from_slice(&name_pointer.to_le_bytes());
    message
}

/// Spends the events of the network inside the guest.
pub(super) fn pump(cpu: &mut Cpu) {
    let events = match cpu.dplay.net.as_ref() {
        Some(net) => net.drain_events(),
        None => return,
    };
    for event in events {
        match event {
            NetEvent::AddPlayer(player) => {
                if !cpu.dplay.players.iter().any(|p| p.id == player.id) {
                    cpu.dplay.players.push(player.clone());
                    let current = cpu.dplay.players.len() as u32;
                    let message = player_message(
                        cpu,
                        player.id,
                        &player.name,
                        &player.data,
                        current,
                    );
                    cpu.dplay.push(SYSTEM, message);
                }
            }
            NetEvent::RemovePlayer(id) => {
                let name = cpu
                    .dplay
                    .players
                    .iter()
                    .find(|p| p.id == id)
                    .map(|p| p.name.clone())
                    .unwrap_or_default();
                cpu.dplay.players.retain(|p| p.id != id);
                let message = destroy_message(cpu, id, &name);
                cpu.dplay.push(SYSTEM, message);
            }
            NetEvent::PlayerDataSet(id, data) => {
                if let Some(player) = cpu.dplay.players.iter_mut().find(|p| p.id == id) {
                    player.data = data.clone();
                }
                let mut message = vec![0u8; 20];
                message[0..4].copy_from_slice(&0x0102u32.to_le_bytes());
                message[4..8].copy_from_slice(&PLAYERTYPE.to_le_bytes());
                message[8..12].copy_from_slice(&id.to_le_bytes());
                let size = data.len() as u32;
                if size > 0 {
                    let pointer = cpu.mem.alloc(size);
                    cpu.mem.write_bytes(pointer, &data);
                    message[12..16].copy_from_slice(&pointer.to_le_bytes());
                }
                message[16..20].copy_from_slice(&size.to_le_bytes());
                cpu.dplay.push(SYSTEM, message);
            }
            NetEvent::Message { from, data } => {
                cpu.dplay.push(from, data);
            }
            NetEvent::HostClosed => {
                cpu.dplay.net = None;
            }
        }
    }
    // Keep the local player's id in step with the session.
    if let Some(net) = &cpu.dplay.net {
        cpu.dplay.local_id = net.local_id();
    }
}

/// Notices when a player was created.
pub(super) fn created(cpu: &mut Cpu, player: &Player) {
    if let Some(net) = &cpu.dplay.net {
        net.send_player(player);
    }
}

/// Sends the data of a message through the session.
pub(super) fn sent(cpu: &mut Cpu, from: u32, to: u32, data: &[u8], loop_back: bool) {
    if let Some(net) = &cpu.dplay.net {
        net.send_data(from, to, data);
    }
    if loop_back {
        cpu.dplay.push(from, data.to_vec());
    }
}

/// The Open call: starts a session or joins one.
pub(super) fn open(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    let lpsd = args[1];
    let flags = args[2];
    if lpsd == 0 || cpu.mem.read_u32(lpsd) < 40 {
        return finish(cpu, DPERR_INVALIDOBJECT, continuation);
    }
    if flags & DPOPEN_CREATE != 0 {
        let mut app_guid = [0u8; 16];
        for (index, byte) in app_guid.iter_mut().enumerate() {
            *byte = cpu.mem.read_u8(lpsd + 24 + index as u32);
        }
        let name_pointer = cpu.mem.read_u32(lpsd + 48);
        let name = if name_pointer == 0 {
            "Trivarda".to_string()
        } else {
            cpu.mem.read_cstr(name_pointer, 64)
        };
        let password = read_password(cpu, lpsd);
        let desc_flags = cpu.mem.read_u32(lpsd + 4);
        let max_players = cpu.mem.read_u32(lpsd + 40).max(2);
        let guid = random_guid();
        for (index, byte) in guid.iter().enumerate() {
            cpu.mem.write_u8(lpsd + 8 + index as u32, *byte);
        }
        cpu.mem.write_u32(lpsd + 44, 0);
        match create_host(
            guid,
            app_guid,
            name.clone(),
            max_players,
            password.clone(),
            desc_flags,
        ) {
            Ok(net) => {
                cpu.dplay.local_id = net.local_id();
                cpu.dplay.net = Some(net);
                cpu.dplay.session = Some(SessionInfo {
                    guid,
                    app_guid,
                    name,
                    max_players,
                    password,
                    flags: desc_flags,
                });
                finish(cpu, S_OK, continuation)
            }
            Err(_) => finish(cpu, DPERR_CANTCREATESESSION, continuation),
        }
    } else if flags & DPOPEN_JOIN != 0 {
        let mut guid = [0u8; 16];
        for (index, byte) in guid.iter_mut().enumerate() {
            *byte = cpu.mem.read_u8(lpsd + 8 + index as u32);
        }
        let Some(advert) = cpu.dplay.sessions.map.get(&guid).cloned() else {
            return finish(cpu, DPERR_NOSESSIONS, continuation);
        };
        let password = read_password(cpu, lpsd);
        match join(advert.addr, guid, advert.app_guid, &password) {
            Ok(net) => {
                cpu.dplay.local_id = net.local_id();
                cpu.dplay.net = Some(net);
                cpu.dplay.session = Some(SessionInfo {
                    guid,
                    app_guid: advert.app_guid,
                    name: advert.name,
                    max_players: advert.max_players,
                    password,
                    flags: advert.flags,
                });
                finish(cpu, S_OK, continuation)
            }
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                finish(cpu, DPERR_INVALIDPASSWORD, continuation)
            }
            Err(_) => finish(cpu, DPERR_NOSESSIONS, continuation),
        }
    } else {
        finish(cpu, S_OK, continuation)
    }
}

/// Closes the session.
pub(super) fn close(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 1);
    if let Some(net) = cpu.dplay.net.take() {
        net.close();
    }
    cpu.dplay.players.clear();
    finish(cpu, S_OK, continuation)
}

/// Destroys a player of the session.
pub(super) fn destroy_player(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    let id = args[1];
    if let Some(net) = &cpu.dplay.net {
        net.send_destroy(id);
    } else if !cpu.dplay.players.iter().any(|p| p.id == id) {
        return finish(cpu, DPERR_INVALIDPLAYER, continuation);
    }
    cpu.dplay.players.retain(|p| p.id != id);
    finish(cpu, S_OK, continuation)
}

/// Enumerates the players of the session.
pub(super) fn enum_players(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 5);
    pump(cpu);
    let callback = args[2];
    let context = args[3];
    let players = cpu.dplay.players.clone();
    if callback != 0 {
        for player in players {
            let name = cpu.mem.alloc_string(&player.name);
            let dpname = cpu.mem.alloc(16);
            cpu.mem.write_u32(dpname, 16);
            cpu.mem.write_u32(dpname + 4, 0);
            cpu.mem.write_u32(dpname + 8, name);
            cpu.mem.write_u32(dpname + 12, name);
            call_back(cpu, callback, &[player.id, PLAYERTYPE, dpname, 0, context]);
            if cpu.r(Reg::Eax) == 0 {
                break;
            }
        }
    }
    finish(cpu, S_OK, continuation)
}

fn parse_advert(data: &[u8], from: SocketAddr) -> Option<Advert> {
    if !data.starts_with(ANNOUNCE) {
        return None;
    }
    let mut at = ANNOUNCE.len();
    let guid: [u8; 16] = data.get(at..at + 16)?.try_into().ok()?;
    at += 16;
    let app_guid: [u8; 16] = data.get(at..at + 16)?.try_into().ok()?;
    at += 16;
    let max_players = get_u32(data, at)?;
    at += 4;
    let current_players = get_u32(data, at)?;
    at += 4;
    let name_bytes = get_bytes(data, &mut at)?;
    let tcp_port = u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?);
    let flags = get_u32(data, at + 2).unwrap_or(0);
    Some(Advert {
        guid,
        app_guid,
        name: String::from_utf8_lossy(name_bytes).to_string(),
        max_players,
        current_players,
        addr: SocketAddr::new(from.ip(), tcp_port),
        flags,
    })
}

/// Reads the password of a session descriptor, when it has one.
fn read_password(cpu: &mut Cpu, lpsd: u32) -> String {
    let pointer = cpu.mem.read_u32(lpsd + 52);
    if pointer == 0 {
        String::new()
    } else {
        cpu.mem.read_cstr(pointer, 64)
    }
}

fn discover(timeout: Duration) -> Vec<Advert> {
    let mut found = Vec::new();
    let Ok(socket) = UdpSocket::bind(("0.0.0.0", 0)) else {
        return found;
    };
    let _ = socket.set_broadcast(true);
    let _ = socket.set_read_timeout(Some(Duration::from_millis(20)));
    for target in ["127.0.0.1:46460".to_string(), format!("255.255.255.255:{UDP_PORT}")] {
        let _ = socket.send_to(DISCOVER, &target);
    }
    let started = Instant::now();
    let mut buffer = [0u8; 1024];
    while started.elapsed() < timeout {
        match socket.recv_from(&mut buffer) {
            Ok((count, from)) => {
                if let Some(advert) = parse_advert(&buffer[..count], from) {
                    if !found.iter().any(|a: &Advert| a.guid == advert.guid) {
                        found.push(advert);
                    }
                }
            }
            Err(error)
                if error.kind() == io::ErrorKind::WouldBlock
                    || error.kind() == io::ErrorKind::TimedOut =>
            {
                if started.elapsed() >= timeout {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    found
}

fn write_session_desc(cpu: &mut Cpu, pointer: u32, info: &SessionInfo) {
    for offset in (0..DPSESSIONDESC2_SIZE).step_by(4) {
        cpu.mem.write_u32(pointer + offset, 0);
    }
    cpu.mem.write_u32(pointer, DPSESSIONDESC2_SIZE);
    cpu.mem.write_u32(pointer + 4, info.session_flags());
    for (index, byte) in info.guid.iter().enumerate() {
        cpu.mem.write_u8(pointer + 8 + index as u32, *byte);
    }
    for (index, byte) in info.app_guid.iter().enumerate() {
        cpu.mem.write_u8(pointer + 24 + index as u32, *byte);
    }
    cpu.mem.write_u32(pointer + 40, info.max_players);
    let name = cpu.mem.alloc_string(&info.name);
    cpu.mem.write_u32(pointer + 48, name);
    if !info.password.is_empty() {
        let password = cpu.mem.alloc_string(&info.password);
        cpu.mem.write_u32(pointer + 52, password);
    }
}

/// Reads the descriptor of the session.
pub(super) fn get_session_desc(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    let Some(info) = cpu.dplay.session.clone() else {
        return finish(cpu, DPERR_INVALIDOBJECT, continuation);
    };
    let size_at = args[2];
    let room = if size_at != 0 { cpu.mem.read_u32(size_at) } else { 0 };
    if size_at != 0 {
        cpu.mem.write_u32(size_at, DPSESSIONDESC2_SIZE);
    }
    if args[1] != 0 && room >= DPSESSIONDESC2_SIZE {
        write_session_desc(cpu, args[1], &info);
        return finish(cpu, S_OK, continuation);
    }
    finish(cpu, DPERR_BUFFERTOOSMALL, continuation)
}

/// Sets the data a player carries and tells the other players.
pub(super) fn set_player_data(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 5);
    let id = args[1];
    let size = args[3].min(4096);
    let data = if args[2] != 0 && size > 0 {
        cpu.mem.read_bytes(args[2], size as usize)
    } else {
        Vec::new()
    };
    let Some(player) = cpu.dplay.players.iter_mut().find(|p| p.id == id) else {
        return finish(cpu, DPERR_INVALIDPLAYER, continuation);
    };
    player.data = data.clone();
    if let Some(net) = &cpu.dplay.net {
        net.send_player_data(id, &data);
    }
    finish(cpu, S_OK, continuation)
}

/// Changes the descriptor of the session.
pub(super) fn set_session_desc(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    if args[1] != 0 && cpu.mem.read_u32(args[1]) >= DPSESSIONDESC2_SIZE {
        let mut info = cpu.dplay.session.clone();
        let max_players = cpu.mem.read_u32(args[1] + 40);
        let name_pointer = cpu.mem.read_u32(args[1] + 48);
        let name = if name_pointer != 0 {
            cpu.mem.read_cstr(name_pointer, 64)
        } else {
            String::new()
        };
        let desc_flags = cpu.mem.read_u32(args[1] + 4);
        let password = read_password(cpu, args[1]);
        let mut updated = None;
        if let Some(info) = info.as_mut() {
            info.max_players = max_players;
            if !name.is_empty() {
                info.name = name;
            }
            info.flags = desc_flags;
            info.password = password;
            updated = Some((info.password.clone(), info.flags));
        }
        cpu.dplay.session = info;
        if let Some((password, flags)) = updated {
            if let Some(net) = &cpu.dplay.net {
                net.set_password(&password);
                net.set_flags(flags);
            }
        }
    }
    finish(cpu, S_OK, continuation)
}

/// Enumerates the sessions of the LAN.
pub(super) fn enum_sessions(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 6);
    let timeout = Duration::from_millis((args[2] as u64).clamp(20, 250));
    let adverts = discover(timeout);
    if crate::win32::trace_wanted("dplay", "EnumSessions") {
        eprintln!("dplay EnumSessions found {} session(s)", adverts.len());
    }
    for advert in adverts {
        cpu.dplay.sessions.map.insert(advert.guid, advert);
    }
    let callback = args[3];
    let context = args[4];
    let found: Vec<Advert> = cpu.dplay.sessions.map.values().cloned().collect();
    if callback != 0 {
        for advert in found {
            let sd = cpu.mem.alloc(DPSESSIONDESC2_SIZE);
            for offset in (0..DPSESSIONDESC2_SIZE).step_by(4) {
                cpu.mem.write_u32(sd + offset, 0);
            }
            cpu.mem.write_u32(sd, DPSESSIONDESC2_SIZE);
            cpu.mem.write_u32(sd + 4, advert.flags);
            for (index, byte) in advert.guid.iter().enumerate() {
                cpu.mem.write_u8(sd + 8 + index as u32, *byte);
            }
            for (index, byte) in advert.app_guid.iter().enumerate() {
                cpu.mem.write_u8(sd + 24 + index as u32, *byte);
            }
            cpu.mem.write_u32(sd + 40, advert.max_players);
            cpu.mem.write_u32(sd + 44, advert.current_players);
            let name = cpu.mem.alloc_string(&advert.name);
            cpu.mem.write_u32(sd + 48, name);
            let timeout_at = cpu.mem.alloc(4);
            cpu.mem.write_u32(timeout_at, 0);
            let returned = call_back(cpu, callback, &[sd, timeout_at, 0, context]);
            if crate::win32::trace_wanted("dplay", "EnumSessions") {
                eprintln!(
                    "dplay EnumSessions callback {} returned {} eax {}",
                    advert.name,
                    returned,
                    cpu.r(Reg::Eax)
                );
            }
            if cpu.r(Reg::Eax) == 0 {
                break;
            }
        }
    }
    finish(cpu, S_OK, continuation)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_message_has_the_directplay_name_layout() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let message = player_message(&mut cpu, 7, "Ada", &[1, 2, 3], 2);
        assert_eq!(message.len(), 48);
        assert_eq!(get_u32(&message, 0), Some(3));
        assert_eq!(get_u32(&message, 8), Some(7));
        assert_eq!(get_u32(&message, 12), Some(2));
        assert_eq!(get_u32(&message, 20), Some(3));
        assert_eq!(get_u32(&message, 24), Some(16));
        let name = get_u32(&message, 32).unwrap();
        assert_eq!(cpu.mem.read_cstr(name, 8), "Ada");
    }
}

/// Writes the name of a player in the structure the game gives.
pub(super) fn get_player_name(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 4);
    pump(cpu);
    let Some(player) = cpu.dplay.players.iter().find(|p| p.id == args[1]) else {
        return finish(cpu, DPERR_INVALIDPLAYER, continuation);
    };
    let name = cpu.mem.alloc_string(&player.name);
    if args[2] != 0 {
        cpu.mem.write_u32(args[2], 16);
        cpu.mem.write_u32(args[2] + 4, 0);
        cpu.mem.write_u32(args[2] + 8, name);
        cpu.mem.write_u32(args[2] + 12, name);
    }
    finish(cpu, S_OK, continuation)
}
