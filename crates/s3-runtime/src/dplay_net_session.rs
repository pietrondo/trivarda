//! Host and client loops of the DirectPlay session.

use super::*;
use std::net::UdpSocket;
use std::thread;


pub(super) fn start_host(shared: Arc<Mutex<Shared>>, listener: TcpListener) {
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
                    put_u32(
                        &mut reply,
                        if guard.password.is_empty() {
                            guard.flags
                        } else {
                            guard.flags | DPSESSION_PASSWORDREQUIRED
                        },
                    );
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
                    // A session with a password reads the first frame of
                    // the client, which carries the password it typed.
                    let mut stream = stream;
                    let host_password = shared.lock().unwrap().password.clone();
                    if !host_password.is_empty() {
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                        let allowed = match read_frame(&mut stream) {
                            Ok((8, payload)) => payload == host_password.as_bytes(),
                            _ => false,
                        };
                        if !allowed {
                            let _ = write_frame(&mut stream, 9, &[]);
                            continue;
                        }
                        let _ = stream.set_read_timeout(None);
                    }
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

pub(super) fn client_reader_loop(shared: Arc<Mutex<Shared>>, mut stream: TcpStream) {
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

