//! Límites por IP para el emparejador/relay público.
//!
//! Evita que una sola máquina abra cientos de conexiones o inunde de
//! peticiones el registro. Los túneles son conexiones largas, así que el
//! límite de simultáneas deja sitio a varios servidores tras el mismo NAT.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Conexiones simultáneas permitidas por IP.
const MAX_ACTIVE: usize = 32;
/// Peticiones permitidas por IP dentro de la ventana.
const MAX_REQUESTS: u32 = 120;
const WINDOW: Duration = Duration::from_secs(10);

pub struct Limits {
    active: Mutex<HashMap<IpAddr, usize>>,
    hits: Mutex<HashMap<IpAddr, (Instant, u32)>>,
}

impl Limits {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            active: Mutex::new(HashMap::new()),
            hits: Mutex::new(HashMap::new()),
        })
    }

    /// Reserva una conexión para esa IP; el permiso la libera al soltarse.
    pub fn enter(self: &Arc<Self>, ip: IpAddr) -> Option<Permit> {
        let mut active = self.active.lock().unwrap_or_else(|e| e.into_inner());
        let count = active.entry(ip).or_insert(0);
        if *count >= MAX_ACTIVE {
            return None;
        }
        *count += 1;
        Some(Permit {
            limits: Arc::clone(self),
            ip,
        })
    }

    /// Ocupación actual por IP: (IP, conexiones, peticiones en la ventana).
    pub fn snapshot(&self) -> Vec<(IpAddr, usize, u32)> {
        let active = self.active.lock().unwrap_or_else(|e| e.into_inner());
        let mut hits = self.hits.lock().unwrap_or_else(|e| e.into_inner());
        hits.retain(|_, (since, _)| since.elapsed() < WINDOW);
        let mut ips: Vec<IpAddr> = active.keys().chain(hits.keys()).copied().collect();
        ips.sort();
        ips.dedup();
        ips.into_iter()
            .map(|ip| {
                let connections = active.get(&ip).copied().unwrap_or(0);
                let requests = hits.get(&ip).map_or(0, |(_, count)| *count);
                (ip, connections, requests)
            })
            .collect()
    }

    /// Ventana deslizante simple de peticiones por IP.
    pub fn allow_request(&self, ip: IpAddr) -> bool {
        let mut hits = self.hits.lock().unwrap_or_else(|e| e.into_inner());
        let entry = hits.entry(ip).or_insert((Instant::now(), 0));
        if entry.0.elapsed() >= WINDOW {
            *entry = (Instant::now(), 0);
        }
        if entry.1 >= MAX_REQUESTS {
            return false;
        }
        entry.1 += 1;
        true
    }
}

pub struct Permit {
    limits: Arc<Limits>,
    ip: IpAddr,
}

impl Drop for Permit {
    fn drop(&mut self) {
        let mut active = self.limits.active.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(count) = active.get_mut(&self.ip) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                active.remove(&self.ip);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limita_conexiones_simultaneas() {
        let limits = Limits::new();
        let ip: IpAddr = "203.0.113.7".parse().expect("IP");
        let permits: Vec<Permit> = (0..MAX_ACTIVE).filter_map(|_| limits.enter(ip)).collect();
        assert_eq!(permits.len(), MAX_ACTIVE);
        assert!(limits.enter(ip).is_none());
    }

    #[test]
    fn la_ventana_de_peticiones_se_llena() {
        let limits = Limits::new();
        let ip: IpAddr = "203.0.113.8".parse().expect("IP");
        for _ in 0..MAX_REQUESTS {
            assert!(limits.allow_request(ip));
        }
        assert!(!limits.allow_request(ip));
    }
}
