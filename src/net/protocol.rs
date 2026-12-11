//! Protocolo del emparejador: una línea JSON por petición y respuesta.

use serde::{Deserialize, Serialize};

use super::discovery::Peer;

/// Ocupación del relay y actividad por IP (panel del operador).
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Metrics {
    pub salas: Vec<RoomMetric>,
    pub ips: Vec<IpMetric>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct RoomMetric {
    pub kingdom: String,
    pub addr: String,
    pub players: u32,
    pub free: u32,
    pub locked: bool,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct IpMetric {
    pub ip: String,
    pub connections: usize,
    pub requests: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub(super) enum Request {
    Registro {
        sala: Peer,
        #[serde(default)]
        token: String,
    },
    Lista {
        #[serde(default)]
        token: String,
    },
    Tunel {
        sala: String,
        #[serde(default)]
        token: String,
    },
    Jugar {
        sala: String,
        #[serde(default)]
        token: String,
    },
    Metricas {
        #[serde(default)]
        token: String,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub(super) enum Response {
    Ok,
    Listo,
    Ocupado,
    Salas { salas: Vec<Peer> },
    Metricas { metricas: Metrics },
    Error { mensaje: String },
}

/// Token de la sala (`MUD_ROOM_TOKEN`); vacío = sala abierta.
/// Cada simulación puede usar uno distinto.
pub(super) fn token() -> String {
    std::env::var("MUD_ROOM_TOKEN").unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_peticion_de_lista_lleva_token_opcional() {
        let json = serde_json::to_string(&Request::Lista {
            token: "secreto".into(),
        })
        .expect("serializa");
        assert!(json.contains(r#""tipo":"lista""#));
        let back: Request = serde_json::from_str(r#"{"tipo":"lista"}"#).expect("sin token");
        match back {
            Request::Lista { token } => assert_eq!(token, ""),
            _ => panic!("se esperaba una lista"),
        }
    }

    #[test]
    fn una_sala_se_registra_y_se_recupera() {
        let peer = Peer {
            kingdom: "Eldoria".into(),
            addr: "203.0.113.9:2323".into(),
            seed: 7,
            players: 2,
            relay: "203.0.113.5:24000".into(),
            free: 3,
            locked: false,
        };
        let json = serde_json::to_string(&Request::Registro {
            sala: peer,
            token: "secreto".into(),
        })
        .expect("serializa");
        let back: Request = serde_json::from_str(&json).expect("deserializa");
        match back {
            Request::Registro { sala, token } => {
                assert_eq!(sala.addr, "203.0.113.9:2323");
                assert_eq!(token, "secreto");
            }
            _ => panic!("se esperaba un registro"),
        }
    }
}
