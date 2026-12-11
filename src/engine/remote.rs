//! Conexión del portal con otra simulación (cliente TCP).
//!
//! Mientras está conectado, la TUI no ejecuta comandos en su mundo local:
//! los envía al servidor y pinta el mapa y el estado de la foto que este
//! devuelve. Al salir del portal remoto se desconecta y vuelve a jugar solo.

use std::io;
use std::time::{Duration, Instant};

use crate::net::client::{Client, CLOSED, SNAPSHOT_PREFIX};
use crate::net::discovery::{Discovery, Peer};
use crate::net::snapshot::Snapshot;
use crate::ui;
use crate::world::lock;

use super::Game;

/// Cada cuánto se pide una foto nueva para reflejar el paso del tiempo,
/// los mobs y los demás aventureros.
const REFRESH: Duration = Duration::from_millis(800);

pub(super) struct Remote {
    client: Client,
    snapshot: Snapshot,
    last_state: Instant,
}

impl Remote {
    /// Conecta, entra por el portal del servidor y espera su primera foto.
    fn connect(addr: &str, relay: Option<&str>, name: &str) -> io::Result<(Remote, Vec<String>)> {
        let client = match relay.filter(|value| !value.is_empty()) {
            Some(relay) => Client::connect_relay(relay, addr, name)?,
            None => Client::connect(addr, name)?,
        };
        client.send("__portal");
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut lines = Vec::new();
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            let Some(line) = client.recv_timeout(left) else {
                break;
            };
            if line == CLOSED {
                break;
            }
            let line = line.strip_prefix("> ").unwrap_or(&line).to_string();
            if let Some(json) = line.strip_prefix(SNAPSHOT_PREFIX) {
                if let Ok(snapshot) = serde_json::from_str::<Snapshot>(json) {
                    let remote = Remote {
                        client,
                        snapshot,
                        last_state: Instant::now(),
                    };
                    return Ok((remote, lines));
                }
                continue;
            }
            if !line.trim().is_empty() {
                lines.push(line);
            }
        }
        Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "el servidor no devolvió el mundo",
        ))
    }

    fn send(&self, line: &str) {
        self.client.send(line);
    }
}

impl Game {
    /// Foto del reino remoto, si el portal está conectado.
    pub fn remote_snapshot(&self) -> Option<&Snapshot> {
        self.remote.as_ref().map(|r| &r.snapshot)
    }

    /// Dirección de la simulación a la que apunta el portal. Se puede
    /// forzar con `MUD_REMOTE_ADDR` para entrar en otro servidor.
    pub fn set_remote_addr(&mut self, addr: String) {
        self.remote_addr = addr;
    }

    /// Conecta la escucha de simulaciones anunciadas por la red local.
    pub fn set_discovery(&mut self, discovery: Discovery) {
        self.discovery = Some(discovery);
    }

    /// Conecta al pisar el portal y se desconecta al salir de él.
    pub(super) fn refresh_online(&mut self) {
        let inside = {
            let world = lock(&self.world);
            world.portal() == self.player.room
        };
        if !inside {
            // Al alejarse del portal se rearma la conexión para la próxima
            // visita, aunque la anterior se cerrara desde el otro lado.
            self.portal_armed = true;
        }
        if inside && !self.online && self.portal_armed {
            self.portal_armed = false;
            // Una dirección forzada manda: se entra sin abrir el selector.
            let forced = std::env::var("MUD_REMOTE_ADDR")
                .ok()
                .is_some_and(|value| !value.trim().is_empty());
            if forced {
                self.connect_remote(None);
            } else {
                // La TUI abre el selector con las simulaciones descubiertas.
                self.portal_pending = true;
            }
        } else if !inside && self.online {
            self.disconnect("Cruzas el portal de vuelta: sigues en solitario.");
        }
    }

    /// Conecta a la simulación elegida, por relay si su sala lo indica.
    pub(super) fn connect_remote(&mut self, target: Option<Peer>) {
        self.portal_pending = false;
        let forced = std::env::var("MUD_REMOTE_ADDR")
            .ok()
            .filter(|value| !value.trim().is_empty());
        let (addr, relay) = match target {
            Some(peer) => (peer.addr, peer.relay),
            None => (
                forced.unwrap_or_else(|| self.remote_addr.clone()),
                String::new(),
            ),
        };
        if addr.is_empty() {
            ui::error("No hay ninguna simulación a la que conectar el portal.");
            return;
        }
        let me = self.player.name.clone();
        match Remote::connect(&addr, Some(&relay), &me) {
            Ok((remote, lines)) => {
                self.remote = Some(remote);
                self.online = true;
                let via = if relay.is_empty() {
                    String::new()
                } else {
                    format!(" (vía relay {relay})")
                };
                ui::success(&format!(
                    "El portal te conecta a la simulación {addr}{via}."
                ));
                for line in lines {
                    ui::text(&plain(&line));
                }
            }
            Err(e) => ui::error(&format!("No se pudo conectar con {addr}: {e}.")),
        }
    }

    /// Lee lo que llega del servidor: chat, mundo, cierres y fotos.
    pub(super) fn poll_remote(&mut self) {
        let Some(remote) = self.remote.as_mut() else {
            self.online = false;
            return;
        };
        let (lines, closed) = remote.client.drain();
        let mut leave = None;
        for line in lines {
            if line == CLOSED {
                leave = Some("La conexión con la simulación se cerró.");
                continue;
            }
            let line = line.strip_prefix("> ").unwrap_or(&line).to_string();
            if let Some(json) = line.strip_prefix(SNAPSHOT_PREFIX) {
                if let Ok(snapshot) = serde_json::from_str::<Snapshot>(json) {
                    if !snapshot.portal.is_empty() && snapshot.you.room != snapshot.portal {
                        leave = Some("Sales del portal: vuelves a tu mundo en solitario.");
                    }
                    remote.snapshot = snapshot;
                }
                continue;
            }
            if !line.trim().is_empty() {
                ui::text(&plain(&line));
            }
        }
        if !closed && remote.last_state.elapsed() >= REFRESH {
            remote.send("__estado");
            remote.last_state = Instant::now();
        }
        if let Some(reason) = leave {
            self.disconnect(reason);
        }
    }

    /// Envía un comando a la simulación conectada.
    pub(super) fn send_remote(&self, line: &str) {
        if let Some(remote) = &self.remote {
            remote.send(line);
            remote.send("__estado");
        }
    }

    /// Cierra la conexión y vuelve al mundo local.
    pub(super) fn disconnect(&mut self, reason: &str) {
        if let Some(remote) = self.remote.take() {
            remote.send("salir");
        }
        if self.online {
            ui::dim(reason);
        }
        self.online = false;
    }
}

/// Quita secuencias ANSI y retornos de carro de lo que envía el servidor.
fn plain(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            for next in chars.by_ref() {
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
        } else if c != '\r' && !c.is_control() {
            out.push(c);
        }
    }
    out
}
