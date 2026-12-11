//! Descubrimiento de simulaciones en la red local, estilo P2P ligero.
//!
//! Cada servidor manda por UDP (broadcast y loopback) un latido con su
//! reino, su dirección TCP, la semilla y cuántos jugadores tiene. La TUI
//! escucha esos latidos y los ofrece en el portal; así no hay que escribir
//! direcciones a mano.

use std::collections::HashMap;
use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::world::{lock, World};

/// Puerto UDP de descubrimiento (`MUD_DISCOVERY_PORT` lo cambia).
pub const DEFAULT_PORT: u16 = 23233;
/// Un latido deja de contar si no se repite en este tiempo.
const TTL: Duration = Duration::from_secs(8);
/// Cada cuánto se anuncia una simulación.
const BEAT: Duration = Duration::from_secs(2);

fn is_zero(value: &u32) -> bool {
    *value == 0
}

/// Simulación anunciada en la red.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Peer {
    pub kingdom: String,
    /// Dirección TCP a la que conectarse.
    pub addr: String,
    pub seed: u64,
    pub players: u32,
    /// Relay por el que entrar si el servidor no tiene puerto abierto.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub relay: String,
    /// Túneles libres en el relay (0 si no usa relay).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub free: u32,
    /// La sala pide token (`MUD_ROOM_TOKEN`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
}

struct Entry {
    peer: Peer,
    seen: Instant,
}

/// Escucha de latidos de otras simulaciones.
#[derive(Clone)]
pub struct Discovery {
    peers: Arc<Mutex<HashMap<String, Entry>>>,
}

impl Discovery {
    /// Empieza a escuchar en el puerto de descubrimiento.
    pub fn start() -> io::Result<Discovery> {
        let socket = bind_shared(port())?;
        socket.set_read_timeout(Some(Duration::from_millis(400)))?;
        let peers: Arc<Mutex<HashMap<String, Entry>>> = Arc::new(Mutex::new(HashMap::new()));
        let store = Arc::clone(&peers);
        thread::spawn(move || loop {
            let mut buf = [0u8; 2048];
            match socket.recv_from(&mut buf) {
                Ok((len, _from)) => {
                    if let Ok(peer) = serde_json::from_slice::<Peer>(&buf[..len]) {
                        let mut map = store.lock().unwrap_or_else(|e| e.into_inner());
                        map.insert(
                            peer.addr.clone(),
                            Entry {
                                peer,
                                seen: Instant::now(),
                            },
                        );
                    }
                }
                Err(e)
                    if e.kind() == io::ErrorKind::WouldBlock
                        || e.kind() == io::ErrorKind::TimedOut => {}
                Err(_) => thread::sleep(Duration::from_millis(200)),
            }
        });
        Ok(Discovery { peers })
    }

    /// Simulaciones vistas hace poco, ordenadas por reino y dirección.
    pub fn peers(&self) -> Vec<Peer> {
        let map = self.peers.lock().unwrap_or_else(|e| e.into_inner());
        let mut list: Vec<Peer> = map
            .values()
            .filter(|entry| entry.seen.elapsed() < TTL)
            .map(|entry| entry.peer.clone())
            .collect();
        list.sort_by(|a, b| {
            a.kingdom
                .to_lowercase()
                .cmp(&b.kingdom.to_lowercase())
                .then_with(|| a.addr.cmp(&b.addr))
        });
        list
    }
}

/// Anuncia una simulación mientras el servidor siga vivo.
pub fn announce(addr: SocketAddr, world: &Arc<Mutex<World>>, stop: Arc<AtomicBool>) {
    let Ok(socket) = UdpSocket::bind("0.0.0.0:0") else {
        return;
    };
    let _ = socket.set_broadcast(true);
    let broadcast = SocketAddr::from(([255, 255, 255, 255], port()));
    let loopback = SocketAddr::from(([127, 0, 0, 1], port()));
    let advertised = advertised_addr(addr);
    let world = Arc::clone(world);
    thread::spawn(move || {
        while !stop.load(Ordering::Relaxed) {
            let peer = {
                let world = lock(&world);
                Peer {
                    kingdom: world.story.kingdom.clone(),
                    addr: advertised.clone(),
                    seed: world.seed,
                    players: world.social.everyone().len() as u32,
                    relay: String::new(),
                    free: 0,
                    locked: false,
                }
            };
            if let Ok(json) = serde_json::to_vec(&peer) {
                let _ = socket.send_to(&json, broadcast);
                // En el mismo equipo el broadcast puede no volver: se manda
                // también por loopback para que otra TUI lo vea.
                let _ = socket.send_to(&json, loopback);
            }
            thread::sleep(BEAT);
        }
    });
}

/// Dirección que pueden usar los demás. Si el servidor escucha en
/// `0.0.0.0`, se anuncia la IP local de la máquina; `MUD_PUBLIC_ADDR`
/// permite anunciar la dirección pública para conexiones entre redes.
pub(super) fn advertised_addr(addr: SocketAddr) -> String {
    if let Ok(public) = std::env::var("MUD_PUBLIC_ADDR") {
        if !public.trim().is_empty() {
            return public;
        }
    }
    if !addr.ip().is_unspecified() {
        return addr.to_string();
    }
    let local = UdpSocket::bind("0.0.0.0:0").and_then(|socket| {
        socket.connect("8.8.8.8:80")?;
        socket.local_addr()
    });
    match local {
        Ok(local) if !local.ip().is_unspecified() => {
            SocketAddr::new(local.ip(), addr.port()).to_string()
        }
        _ => SocketAddr::from(([127, 0, 0, 1], addr.port())).to_string(),
    }
}

fn port() -> u16 {
    std::env::var("MUD_DISCOVERY_PORT")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(DEFAULT_PORT)
}

/// Varias TUI en el mismo equipo deben poder escuchar a la vez.
fn bind_shared(port: u16) -> io::Result<UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};

    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_reuse_address(true)?;
    #[cfg(unix)]
    socket.set_reuse_port(true)?;
    socket.bind(&SocketAddr::from(([0, 0, 0, 0], port)).into())?;
    Ok(socket.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_latido_se_serializa_con_lo_justo() {
        let peer = Peer {
            kingdom: "Eldoria".into(),
            addr: "192.168.1.7:2323".into(),
            seed: 42,
            players: 3,
            relay: String::new(),
            free: 0,
            locked: false,
        };
        let json = serde_json::to_string(&peer).expect("serializa");
        let back: Peer = serde_json::from_str(&json).expect("deserializa");
        assert_eq!(back.kingdom, "Eldoria");
        assert_eq!(back.addr, "192.168.1.7:2323");
        assert_eq!(back.seed, 42);
        assert_eq!(back.players, 3);
    }

    #[test]
    fn una_direccion_concreta_se_anuncia_tal_cual() {
        let addr: SocketAddr = "10.0.0.5:2400".parse().expect("dirección");
        assert_eq!(advertised_addr(addr), "10.0.0.5:2400");
    }
}
