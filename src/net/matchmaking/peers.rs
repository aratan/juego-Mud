//! Registro periódico de la simulación y consultas al emparejador.

use std::io;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use crate::world::{lock, World};

use super::super::discovery::{self, Peer};
use super::super::protocol::{token, Metrics, Request, Response};
use super::super::{relay, tls};

const BEAT: Duration = Duration::from_secs(5);
const TIMEOUT: Duration = Duration::from_millis(900);

/// Renueva el registro de esta simulación mientras viva el servidor.
pub fn register_loop(
    server: String,
    addr: SocketAddr,
    world: Arc<Mutex<World>>,
    stop: Arc<AtomicBool>,
) {
    let reachable = discovery::advertised_addr(addr);
    thread::spawn(move || {
        let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            return;
        };
        runtime.block_on(async move {
            while !stop.load(Ordering::Relaxed) {
                let peer = {
                    let world = lock(&world);
                    Peer {
                        kingdom: world.story.kingdom.clone(),
                        addr: reachable.clone(),
                        seed: world.seed,
                        players: world.social.everyone().len() as u32,
                        relay: server.clone(),
                        free: relay::slots() as u32,
                        locked: !token().is_empty(),
                    }
                };
                let _ = request(
                    &server,
                    &Request::Registro {
                        sala: peer,
                        token: token(),
                    },
                )
                .await;
                for _ in 0..(BEAT.as_millis() / 250) {
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    tokio::time::sleep(Duration::from_millis(250)).await;
                }
            }
        });
    });
}

/// Salas registradas en el emparejador (incluye otras redes).
pub fn list(server: &str) -> io::Result<Vec<Peer>> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        match request(server, &Request::Lista { token: token() }).await? {
            Response::Salas { salas } => Ok(salas),
            Response::Error { mensaje } => Err(io::Error::other(mensaje)),
            _ => Err(io::Error::other("respuesta inesperada del emparejador")),
        }
    })
}

/// Métricas de ocupación del relay (solo con `MUD_MATCH_TOKEN` si está fijado).
pub fn metrics(server: &str) -> io::Result<Metrics> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        match request(
            server,
            &Request::Metricas {
                token: std::env::var("MUD_MATCH_TOKEN").unwrap_or_default(),
            },
        )
        .await?
        {
            Response::Metricas { metricas } => Ok(metricas),
            Response::Error { mensaje } => Err(io::Error::other(mensaje)),
            _ => Err(io::Error::other("respuesta inesperada del emparejador")),
        }
    })
}

async fn request(server: &str, request: &Request) -> io::Result<Response> {
    let mut stream = tls::connect(server).await?;
    let mut json = serde_json::to_string(request)?;
    json.push('\n');
    stream.write_all(json.as_bytes()).await?;
    stream.flush().await?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    tokio::time::timeout(TIMEOUT, reader.read_line(&mut line))
        .await
        .map_err(|_| io::Error::other("el emparejador no responde"))??;
    serde_json::from_str(line.trim())
        .map_err(|e| io::Error::other(format!("respuesta inválida: {e}")))
}
