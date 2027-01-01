//! The network of DirectPlay: discovery on the LAN and messages between
//! the players of a session over TCP.

use std::collections::{HashMap, VecDeque};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

#[path = "dplay_net_session.rs"]
mod session;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::Player;

pub(super) const UDP_PORT: u16 = 46460;
pub(super) const DISCOVER: &[u8] = b"TRIVARDA-DISCOVER";
pub(super) const ANNOUNCE: &[u8] = b"TRIVARDA-SESSION";
/// `DPSESSION_PASSWORDREQUIRED`: the session needs its password to join.
pub(super) const DPSESSION_PASSWORDREQUIRED: u32 = 0x0000_0400;

/// The descriptor of the open session.
#[derive(Clone)]
pub(super) struct SessionInfo {
    pub guid: [u8; 16],
    pub app_guid: [u8; 16],
    pub name: String,
    pub max_players: u32,
    pub password: String,
    pub flags: u32,
}

impl SessionInfo {
    /// The flags of the descriptor, with the password one when it is set.
    pub(super) fn session_flags(&self) -> u32 {
        if self.password.is_empty() {
            self.flags
        } else {
            self.flags | DPSESSION_PASSWORDREQUIRED
        }
    }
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
    pub flags: u32,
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
    password: String,
    flags: u32,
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

/// A host of a new session.
pub(super) fn create_host(
    guid: [u8; 16],
    app_guid: [u8; 16],
    name: String,
    max_players: u32,
    password: String,
    flags: u32,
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
        password,
        flags,
        tcp_port,
        host_local: true,
        local_id: 1,
    }));
    session::start_host(shared.clone(), listener);
    Ok(Net { shared })
}

/// Joins the session of a host.
pub(super) fn join(
    addr: SocketAddr,
    guid: [u8; 16],
    app_guid: [u8; 16],
    password: &str,
) -> io::Result<Net> {
    let mut stream = TcpStream::connect(addr)?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    write_frame(&mut stream, 8, password.as_bytes())?;
    let (kind, payload) = read_frame(&mut stream)?;
    if kind == 9 {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "wrong password"));
    }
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
        password: String::new(),
        flags: 0,
        tcp_port: 0,
        host_local: false,
        local_id,
    }));
    let reader_shared = shared.clone();
    std::thread::spawn(move || session::client_reader_loop(reader_shared, reader_stream));
    Ok(Net { shared })
}

impl Net {
    pub(super) fn local_id(&self) -> u32 {
        self.shared.lock().unwrap().local_id
    }

    pub(super) fn set_password(&self, password: &str) {
        self.shared.lock().unwrap().password = password.to_string();
    }

    pub(super) fn set_flags(&self, flags: u32) {
        self.shared.lock().unwrap().flags = flags;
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn a_password_session_refuses_a_wrong_password_and_accepts_the_right_one() {
        let guid = [1u8; 16];
        let app = [2u8; 16];
        let host = create_host(
            guid,
            app,
            "Trincera".into(),
            4,
            "segreta".into(),
            0,
        )
        .unwrap();
        let port = host.shared.lock().unwrap().tcp_port;
        let addr: SocketAddr = ([127, 0, 0, 1], port).into();
        let wrong = join(addr, guid, app, "sbagliata");
        assert!(
            matches!(wrong, Err(error) if error.kind() == io::ErrorKind::PermissionDenied),
            "a wrong password must not join"
        );
        assert!(host.shared.lock().unwrap().peers.is_empty());
        let client = join(addr, guid, app, "segreta").unwrap();
        client.send_data(client.local_id(), 1, b"ciao");
        let mut got = false;
        for _ in 0..100 {
            for event in host.drain_events() {
                if let NetEvent::Message { data, .. } = event {
                    got = got || data == b"ciao";
                }
            }
            if got {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(got, "the client with the right password talks to the host");
        host.close();
        client.close();
    }
}