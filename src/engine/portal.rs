//! Elección de simulación del portal: propia, descubiertas o por lista.

use crate::net::{discovery::Peer, matchmaking};
use crate::ui;
use crate::world::lock;

use super::Game;

impl Game {
    /// Dirección de la simulación propia, para marcarla en el selector.
    pub fn home_addr(&self) -> &str {
        &self.remote_addr
    }

    /// Simulaciones que puede elegir el portal: las descubiertas y la propia.
    pub fn portal_choices(&self) -> Vec<Peer> {
        let mut peers = self
            .discovery
            .as_ref()
            .map(|discovery| discovery.peers())
            .unwrap_or_default();
        // Salas de otras redes: el emparejador central también las conoce.
        if let Ok(server) = std::env::var("MUD_MATCHMAKER") {
            if !server.trim().is_empty() {
                if let Ok(remote) = matchmaking::list(&server) {
                    for peer in remote {
                        if !peers.iter().any(|known| known.addr == peer.addr) {
                            peers.push(peer);
                        }
                    }
                }
            }
        }
        // La propia simulación puede llegar anunciada con la IP pública o la
        // de LAN: se reconoce por semilla y puerto y se deja una sola entrada.
        let seed = self.seed();
        let own_port = self
            .remote_addr
            .rsplit_once(':')
            .map(|(_, port)| port.to_string());
        peers.retain(|peer| {
            if peer.addr == self.remote_addr {
                return false;
            }
            let same_port = own_port
                .as_deref()
                .is_some_and(|port| peer.addr.ends_with(&format!(":{port}")));
            !(peer.seed == seed && same_port)
        });
        if !self.remote_addr.is_empty() {
            let world = lock(&self.world);
            peers.push(Peer {
                kingdom: world.story.kingdom.clone(),
                addr: self.remote_addr.clone(),
                seed,
                players: world.social.everyone().len() as u32,
                relay: String::new(),
                free: 0,
                locked: !std::env::var("MUD_ROOM_TOKEN")
                    .unwrap_or_default()
                    .is_empty(),
            });
        }
        peers.sort_by(|a, b| {
            (a.addr != self.remote_addr)
                .cmp(&(b.addr != self.remote_addr))
                .then_with(|| a.kingdom.to_lowercase().cmp(&b.kingdom.to_lowercase()))
                .then_with(|| a.addr.cmp(&b.addr))
        });
        peers
    }

    /// El selector del portal está esperando una elección.
    pub fn take_portal_offer(&mut self) -> bool {
        std::mem::take(&mut self.portal_pending)
    }

    /// Conecta a la simulación elegida en el selector.
    pub fn connect_peer(&mut self, peer: Peer) {
        self.connect_remote(Some(peer));
    }

    /// Lista las simulaciones halladas y recuerda cómo elegir una.
    pub(super) fn list_peers(&self) {
        if self.discovery.is_none() {
            ui::dim("El descubrimiento automático no está disponible en esta partida.");
            return;
        }
        let peers = self.portal_choices();
        if peers.is_empty() {
            ui::dim("No se ha descubierto ninguna simulación todavía.");
            ui::dim("Al entrar en el portal se usará la de este servidor.");
            return;
        }
        ui::text("Simulaciones descubiertas en la red:");
        for (index, peer) in peers.iter().enumerate() {
            let own = if peer.addr == self.remote_addr {
                " · este servidor"
            } else {
                ""
            };
            ui::text(&format!(
                "  {}. {} — {} · semilla #{:x} · {} jugadores{}",
                index + 1,
                peer.kingdom,
                peer.addr,
                peer.seed,
                peer.players,
                own
            ));
        }
        ui::dim("Entra en el Portal del Reino para ver el selector de simulaciones.");
    }

    /// Conecta el portal a una simulación de la lista de `reinos`.
    pub(super) fn connect_from_list(&mut self, args: &[String]) {
        if self.online {
            ui::dim("Ya estás conectado: usa «desconectar» para cambiar de simulación.");
            return;
        }
        let inside = {
            let world = lock(&self.world);
            world.portal() == self.player.room
        };
        if !inside {
            ui::error("Entra en el Portal del Reino para conectar desde la lista.");
            return;
        }
        if self.discovery.is_none() {
            ui::error("El descubrimiento automático no está disponible.");
            return;
        }
        let peers = self.portal_choices();
        let chosen = args
            .first()
            .and_then(|value| value.parse::<usize>().ok())
            .filter(|index| *index >= 1 && *index <= peers.len());
        let Some(index) = chosen else {
            ui::error(&format!(
                "Uso: conectar <1-{}> (mira «reinos»).",
                peers.len()
            ));
            return;
        };
        let peer = peers[index - 1].clone();
        self.portal_armed = false;
        self.connect_remote(Some(peer));
    }
}
