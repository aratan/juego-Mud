//! Estado compartido del emparejador: salas, tokens y túneles.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::net::discovery::Peer;
use crate::net::limits::Limits;
use crate::net::tls;

use super::super::protocol::{IpMetric, Metrics, RoomMetric};

pub(super) type Tunnels = Arc<Mutex<HashMap<String, Vec<tls::Stream>>>>;

/// Instantánea para el panel de ocupación (F4 en el selector).
pub(super) fn snapshot(
    salas: &Mutex<HashMap<String, (Peer, Instant)>>,
    tunnels: &Tunnels,
    tokens: &Mutex<HashMap<String, String>>,
    limits: &Limits,
) -> Metrics {
    let rooms = {
        let map = salas.lock().unwrap_or_else(|e| e.into_inner());
        map.values()
            .map(|(sala, _)| sala.clone())
            .collect::<Vec<_>>()
    };
    let known = tokens.lock().unwrap_or_else(|e| e.into_inner());
    let pools = tunnels.lock().unwrap_or_else(|e| e.into_inner());
    let salas = rooms
        .into_iter()
        .map(|room| RoomMetric {
            players: room.players,
            free: pools.get(&room.addr).map_or(0, |pool| pool.len() as u32),
            locked: known.get(&room.addr).is_some_and(|token| !token.is_empty()),
            addr: room.addr,
            kingdom: room.kingdom,
        })
        .collect();
    let ips = limits
        .snapshot()
        .into_iter()
        .map(|(ip, connections, requests)| IpMetric {
            ip: ip.to_string(),
            connections,
            requests,
        })
        .collect();
    drop(known);
    drop(pools);
    Metrics { salas, ips }
}

/// ¿La sala acepta este token? Una sala desconocida se deja abrir.
pub(super) fn room_allows(
    tokens: &Mutex<HashMap<String, String>>,
    sala: &str,
    given: &str,
) -> bool {
    let known = tokens.lock().unwrap_or_else(|e| e.into_inner());
    known
        .get(sala)
        .is_none_or(|expected| expected.is_empty() || expected == given)
}

/// Fija el token de una sala que aún no se había registrado (túnel primero).
pub(super) fn remember_room(tokens: &Mutex<HashMap<String, String>>, sala: &str, given: &str) {
    let mut known = tokens.lock().unwrap_or_else(|e| e.into_inner());
    known
        .entry(sala.to_string())
        .or_insert_with(|| given.to_string());
}

/// Saca un túnel; el servidor repone los que se hayan cerrado.
pub(super) fn next_tunnel(tunnels: &Tunnels, sala: &str) -> Option<tls::Stream> {
    let mut map = tunnels.lock().unwrap_or_else(|e| e.into_inner());
    map.get_mut(sala)?.pop()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn una_sala_con_token_rechaza_otro() {
        let tokens = Mutex::new(HashMap::from([("sala".to_string(), "alfa".to_string())]));
        assert!(room_allows(&tokens, "sala", "alfa"));
        assert!(!room_allows(&tokens, "sala", "beta"));
        assert!(room_allows(&tokens, "otra", "lo-que-sea"));
    }

    #[test]
    fn el_primer_tunel_recuerda_el_token() {
        let tokens = Mutex::new(HashMap::new());
        remember_room(&tokens, "sala", "beta");
        remember_room(&tokens, "sala", "alfa");
        assert!(!room_allows(&tokens, "sala", "alfa"));
    }
}
