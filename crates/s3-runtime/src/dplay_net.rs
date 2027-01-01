//! The network of DirectPlay: discovery on the LAN and messages between
//! the players of a session over TCP.

use std::collections::{HashMap, VecDeque};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::Player;

pub(super) const UDP_PORT: u16 = 46460;
pub(super) const DISCOVER: &[u8] = b"TRIVARDA-DISCOVER";
pub(super) const ANNOUNCE: &[u8] = b"TRIVARDA-SESSION";

/// The descriptor of the open session.
#[derive(Clone)]
pub(super) struct SessionInfo {
    pub guid: [u8; 16],
    pub app_guid: [u8; 16],
    pub name: String,
    pub max_players: u32,
}

/// A session seen on the LAN.
#[derive(Clone)]
pub(super) struct Advert {
    pub guid: [u8; 16],
    pub app_guid: [u8; 16],
    pub name: String,
    pub max_players: u32,
    pub current_players: u32,
    pub addr: SocketAddr,
}

/// The sessions found by EnumSessions.
#[derive(Default)]
pub(super) struct Sessions {
    pub map: HashMap<[u8; 16], Advert>,
}

pub(super) enum NetEvent {
    AddPlayer(Player),
    RemovePlayer(u32),
    PlayerDataSet(u32, Vec<u8>),
    Message { from: u32, data: Vec<u8> },
    HostClosed,
}

struct Shared {
    events: VecDeque<NetEvent>,
    peers: HashMap<u32, TcpStream>,
    host: Option<TcpStream>,
    players: Vec<Player>,
    next_id: u32,
    stop: bool,
    guid: [u8; 16],
    app_guid: [u8; 16],
    name: String,
    max_players: u32,
    tcp_port: u16,
    host_local: bool,
    local_id: u32,
}

/// One side of a DirectPlay session.
pub(super) struct Net {
    shared: Arc<Mutex<Shared>>,
}

fn put_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

pub(super) fn get_u32(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

fn put_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    put_u32(out, bytes.len() as u32);
    out.extend_from_slice(bytes);
}

pub(super) fn get_bytes<'a>(data: &'a [u8], at: &mut usize) -> Option<&'a [u8]> {
    let len = get_u32(data, *at)? as usize;
    *at += 4;
    let bytes = data.get(*at..*at + len)?;
    *at += len;
    Some(bytes)
}

fn write_frame(stream: &mut TcpStream, kind: u8, payload: &[u8]) -> io::Result<()> {
    let len = (payload.len() + 1) as u32;
    stream.write_all(&len.to_le_bytes())?;
    stream.write_all(&[kind])?;
    stream.write_all(payload)?;
    stream.flush()
}

fn read_frame(stream: &mut TcpStream) -> io::Result<(u8, Vec<u8>)> {
    let mut header = [0u8; 4];
    stream.read_exact(&mut header)?;
    let len = u32::from_le_bytes(header) as usize;
    if len == 0 || len > 2 * 1024 * 1024 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "frame too big"));
    }
    let mut body = vec![0u8; len];
    stream.read_exact(&mut body)?;
    Ok((body[0], body[1..].to_vec()))
}

fn player_frame(kind: u8, player: &Player) -> Vec<u8> {
    let mut out = Vec::new();
    put_u32(&mut out, player.id);
    put_bytes(&mut out, player.name.as_bytes());
    put_bytes(&mut out, &player.data);
    let _ = kind;
    out
}

fn data_frame(from: u32, to: u32, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    put_u32(&mut out, from);
    put_u32(&mut out, to);
    out.extend_from_slice(data);
    out
}

pub(super) fn random_guid() -> [u8; 16] {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1);
    let pid = std::process::id() as u64;
    let mut guid = [0u8; 16];
    guid[..8].copy_from_slice(&now.to_le_bytes());
    guid[8..16].copy_from_slice(&(pid ^ (now.rotate_left(17))).to_le_bytes());
    guid[6] = (guid[6] & 0x0f) | 0x40;
    guid[8] = (guid[8] & 0x3f) | 0x80;
    guid
}

fn start_host(shared: Arc<Mutex<Shared>>, listener: TcpListener) {
    // Discovery on UDP.
    let discovery = shared.clone();
    thread::spawn(move || {
        let Ok(socket) = UdpSocket::bind(("0.0.0.0", UDP_PORT)) else {
            return;
        };
        let _ = socket.set_nonblocking(true);
        let mut buffer = [0u8; 256];
        loop {
            {
                let guard = discovery.lock().unwrap();
                if guard.stop {
                    break;
                }
            }
            match socket.recv_from(&mut buffer) {
                Ok((count, from)) if &buffer[..count] == DISCOVER => {
                    let guard = discovery.lock().unwrap();
                    let mut reply = ANNOUNCE.to_vec();
                    reply.extend_from_slice(&guard.guid);
                    reply.extend_from_slice(&guard.app_guid);
                    put_u32(&mut reply, guard.max_players);
                    put_u32(&mut reply, guard.players.len() as u32);
                    put_bytes(&mut reply, guard.name.as_bytes());
                    reply.extend_from_slice(&guard.tcp_port.to_le_bytes());
                    drop(guard);
                    let _ = socket.send_to(&reply, from);
                }
                Ok(_) => {}
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });
    // Connections of the clients.
    thread::spawn(move || {
        let _ = listener.set_nonblocking(true);
        loop {
            let guard = shared.lock().unwrap();
            if guard.stop {
                break;
            }
            drop(guard);
            match listener.accept() {
                Ok((stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_nodelay(true);
                    let id = {
                        let mut guard = shared.lock().unwrap();
                        let id = guard.next_id;
                        guard.next_id += 1;
                        let existing = guard.players.clone();
                        drop(guard);
                        if let Ok(mut writer) = stream.try_clone() {
                            let mut assigned = Vec::new();
                            put_u32(&mut assigned, id);
                            let _ = write_frame(&mut writer, 1, &assigned);
                            for player in &existing {
                                let payload = player_frame(2, player);
                                let _ = write_frame(&mut writer, 2, &payload);
                            }
                            let _ = write_frame(&mut writer, 6, &[]);
                        }
                        let mut guard = shared.lock().unwrap();
                        if let Ok(clone) = stream.try_clone() {
                            guard.peers.insert(id, clone);
                        }
                        guard.local_id = guard.local_id.max(1);
                        id
                    };
                    if let Ok(mut reader) = stream.try_clone() {
                        let peer_shared = shared.clone();
                        thread::spawn(move || {
                            host_peer_loop(peer_shared, id, &mut reader);
                        });
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });
}

fn host_peer_loop(shared: Arc<Mutex<Shared>>, peer_id: u32, stream: &mut TcpStream) {
    loop {
        match read_frame(stream) {
            Ok((kind, payload)) => {
                let mut guard = shared.lock().unwrap();
                if guard.stop {
                    break;
                }
                match kind {
                    2 => {
                        // CreatePlayer
                        let mut at = 0;
                        let Some(id) = get_u32(&payload, 0) else { continue };
                        at += 4;
                        let Some(name) = get_bytes(&payload, &mut at) else { continue };
                        let Some(data) = get_bytes(&payload, &mut at) else { continue };
                        let player = Player {
                            id,
                            name: String::from_utf8_lossy(name).to_string(),
                            data: data.to_vec(),
                        };
                        if !guard.players.iter().any(|known| known.id == id) {
                            guard.players.push(player.clone());
                        }
                        guard.events.push_back(NetEvent::AddPlayer(player));
                        for (other, writer) in guard.peers.iter_mut() {
                            if *other != peer_id {
                                let _ = write_frame(writer, 2, &payload);
                            }
                        }
                    }
                    3 => {
                        // Data
                        let Some(from) = payload.first_chunk::<4>().map(|b| u32::from_le_bytes(*b)) else {
                            continue;
                        };
                        let Some(to) = payload.get(4..8).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes) else {
                            continue;
                        };
                        let data = payload.get(8..).unwrap_or_default().to_vec();
                        if to == 0 || to == 1 {
                            guard.events.push_back(NetEvent::Message { from, data: data.clone() });
                        }
                        for (other, writer) in guard.peers.iter_mut() {
                            if *other == peer_id {
                                continue;
                            }
                            if to == 0 || to == *other {
                                let _ = write_frame(writer, 3, &payload);
                            }
                        }
                    }
                    4 => {
                        if let Some(id) = get_u32(&payload, 0) {
                            guard.players.retain(|p| p.id != id);
                            guard.events.push_back(NetEvent::RemovePlayer(id));
                            for (other, writer) in guard.peers.iter_mut() {
                                if *other != peer_id {
                                    let _ = write_frame(writer, 4, &payload);
                                }
                            }
                        }
                    }
                    7 => {
                        let mut at = 0;
                        if let Some(id) = get_u32(&payload, 0) {
                            at += 4;
                            if let Some(data) = get_bytes(&payload, &mut at) {
                                if let Some(player) =
                                    guard.players.iter_mut().find(|p| p.id == id)
                                {
                                    player.data = data.to_vec();
                                }
                                guard.events.push_back(NetEvent::PlayerDataSet(
                                    id,
                                    data.to_vec(),
                                ));
                                for (other, writer) in guard.peers.iter_mut() {
                                    if *other != peer_id {
                                        let _ = write_frame(writer, 7, &payload);
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            Err(_) => break,
        }
    }
    let mut guard = shared.lock().unwrap();
    guard.peers.remove(&peer_id);
    guard.events.push_back(NetEvent::RemovePlayer(peer_id));
}

fn client_reader_loop(shared: Arc<Mutex<Shared>>, mut stream: TcpStream) {
    loop {
        match read_frame(&mut stream) {
            Ok((kind, payload)) => {
                let mut guard = shared.lock().unwrap();
                if guard.stop {
                    break;
                }
                match kind {
                    2 => {
                        let mut at = 0;
                        let Some(id) = get_u32(&payload, 0) else { continue };
                        at += 4;
                        let Some(name) = get_bytes(&payload, &mut at) else { continue };
                        let Some(data) = get_bytes(&payload, &mut at) else { continue };
                        let player = Player {
                            id,
                            name: String::from_utf8_lossy(name).to_string(),
                            data: data.to_vec(),
                        };
                        if !guard.players.iter().any(|p| p.id == id) {
                            guard.players.push(player.clone());
                        }
                        guard.events.push_back(NetEvent::AddPlayer(player));
                    }
                    3 => {
                        let Some(from) = payload.first_chunk::<4>().map(|b| u32::from_le_bytes(*b)) else {
                            continue;
                        };
                        let data = payload.get(8..).unwrap_or_default().to_vec();
                        guard.events.push_back(NetEvent::Message { from, data });
                    }
                    4 => {
                        if let Some(id) = get_u32(&payload, 0) {
                            guard.players.retain(|p| p.id != id);
                            guard.events.push_back(NetEvent::RemovePlayer(id));
                        }
                    }
                    7 => {
                        let mut at = 0;
                        if let Some(id) = get_u32(&payload, 0) {
                            at += 4;
                            if let Some(data) = get_bytes(&payload, &mut at) {
                                if let Some(player) =
                                    guard.players.iter_mut().find(|p| p.id == id)
                                {
                                    player.data = data.to_vec();
                                }
                                guard.events.push_back(NetEvent::PlayerDataSet(
                                    id,
                                    data.to_vec(),
                                ));
                            }
                        }
                    }
                    5 => {
                        guard.events.push_back(NetEvent::HostClosed);
                        break;
                    }
                    _ => {}
                }
            }
            Err(_) => {
                let mut guard = shared.lock().unwrap();
                guard.events.push_back(NetEvent::HostClosed);
                break;
            }
        }
    }
}

/// A host of a new session.
pub(super) fn create_host(
    guid: [u8; 16],
    app_guid: [u8; 16],
    name: String,
    max_players: u32,
) -> io::Result<Net> {
    let listener = TcpListener::bind(("0.0.0.0", 0))?;
    let tcp_port = listener.local_addr()?.port();
    let shared = Arc::new(Mutex::new(Shared {
        events: VecDeque::new(),
        peers: HashMap::new(),
        host: None,
        players: Vec::new(),
        next_id: 2,
        stop: false,
        guid,
        app_guid,
        name,
        max_players: max_players.max(2),
        tcp_port,
        host_local: true,
        local_id: 1,
    }));
    start_host(shared.clone(), listener);
    Ok(Net { shared })
}

/// Joins the session of a host.
pub(super) fn join(addr: SocketAddr, guid: [u8; 16], app_guid: [u8; 16]) -> io::Result<Net> {
    let mut stream = TcpStream::connect(addr)?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let (kind, payload) = read_frame(&mut stream)?;
    if kind != 1 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "no assignment"));
    }
    let local_id = get_u32(&payload, 0).unwrap_or(2);
    let mut players = Vec::new();
    let mut events = VecDeque::new();
    loop {
        let (kind, payload) = read_frame(&mut stream)?;
        if kind == 6 {
            break;
        }
        if kind == 2 {
            let mut at = 0;
            let Some(id) = get_u32(&payload, 0) else { continue };
            at += 4;
            let Some(name) = get_bytes(&payload, &mut at) else { continue };
            let Some(data) = get_bytes(&payload, &mut at) else { continue };
            let player = Player {
                id,
                name: String::from_utf8_lossy(name).to_string(),
                data: data.to_vec(),
            };
            players.push(player.clone());
            events.push_back(NetEvent::AddPlayer(player));
        }
    }
    let _ = stream.set_read_timeout(None);
    let reader_stream = stream.try_clone()?;
    let shared = Arc::new(Mutex::new(Shared {
        events,
        peers: HashMap::new(),
        host: Some(stream),
        players,
        next_id: local_id + 1,
        stop: false,
        guid,
        app_guid,
        name: String::new(),
        max_players: 8,
        tcp_port: 0,
        host_local: false,
        local_id,
    }));
    let reader_shared = shared.clone();
    thread::spawn(move || client_reader_loop(reader_shared, reader_stream));
    Ok(Net { shared })
}

impl Net {
    pub(super) fn local_id(&self) -> u32 {
        self.shared.lock().unwrap().local_id
    }

    pub(super) fn send_player(&self, player: &Player) {
        let payload = player_frame(2, player);
        let mut guard = self.shared.lock().unwrap();
        if guard.host_local {
            if !guard.players.iter().any(|p| p.id == player.id) {
                guard.players.push(player.clone());
            }
            for writer in guard.peers.values_mut() {
                let _ = write_frame(writer, 2, &payload);
            }
        } else if let Some(host) = guard.host.as_mut() {
            let _ = write_frame(host, 2, &payload);
        }
    }

    pub(super) fn send_data(&self, from: u32, to: u32, data: &[u8]) {
        let payload = data_frame(from, to, data);
        let mut guard = self.shared.lock().unwrap();
        if guard.host_local {
            for (id, writer) in guard.peers.iter_mut() {
                if to == 0 || to == *id {
                    let _ = write_frame(writer, 3, &payload);
                }
            }
        } else if let Some(host) = guard.host.as_mut() {
            let _ = write_frame(host, 3, &payload);
        }
    }

    pub(super) fn send_player_data(&self, id: u32, data: &[u8]) {
        let mut payload = Vec::new();
        put_u32(&mut payload, id);
        put_bytes(&mut payload, data);
        let mut guard = self.shared.lock().unwrap();
        if guard.host_local {
            if let Some(player) = guard.players.iter_mut().find(|p| p.id == id) {
                player.data = data.to_vec();
            }
            for writer in guard.peers.values_mut() {
                let _ = write_frame(writer, 7, &payload);
            }
        } else if let Some(host) = guard.host.as_mut() {
            let _ = write_frame(host, 7, &payload);
        }
    }

    pub(super) fn send_destroy(&self, id: u32) {
        let mut payload = Vec::new();
        put_u32(&mut payload, id);
        let mut guard = self.shared.lock().unwrap();
        if guard.host_local {
            for writer in guard.peers.values_mut() {
                let _ = write_frame(writer, 4, &payload);
            }
        } else if let Some(host) = guard.host.as_mut() {
            let _ = write_frame(host, 4, &payload);
        }
    }

    pub(super) fn close(&self) {
        let mut guard = self.shared.lock().unwrap();
        guard.stop = true;
        for writer in guard.peers.values() {
            let _ = writer.shutdown(std::net::Shutdown::Both);
        }
        if let Some(host) = &guard.host {
            let _ = host.shutdown(std::net::Shutdown::Both);
        }
        guard.peers.clear();
        guard.host = None;
    }

    pub(super) fn drain_events(&self) -> Vec<NetEvent> {
        let mut guard = self.shared.lock().unwrap();
        guard.events.drain(..).collect()
    }
}
