//! Servidor de emparejamiento y relay para simulaciones en redes distintas.
//!
//! Los servidores se registran con su reino y su dirección; las TUI piden
//! la lista desde cualquier red. Con TLS (`MUD_TLS_CERT`/`MUD_TLS_KEY`) el
//! registro, los tokens y las partidas viajan cifrados hasta el relay.
//!
//! Protocolo: una línea JSON por petición y otra por respuesta.

use std::collections::HashMap;
use std::io;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

use super::discovery::Peer;
use super::limits::Limits;
use super::protocol::{Request, Response};

mod peers;
mod rooms;
use super::relay;
use super::tls;
pub use peers::{list, metrics, register_loop};
use rooms::{next_tunnel, remember_room, room_allows, snapshot, Tunnels};

/// Un registro caduca si el servidor no lo renueva.
const TTL: Duration = Duration::from_secs(20);
const TIMEOUT: Duration = Duration::from_millis(900);

/// Arranca el emparejador y no vuelve (modo `--emparejamiento`).
pub fn run(addr: &str, token: Option<String>) -> io::Result<()> {
    let acceptor = tls::server_acceptor()?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        let listener = TcpListener::bind(addr).await?;
        if acceptor.is_some() {
            println!("Emparejamiento TLS escuchando en {addr}.");
        } else {
            println!("Emparejamiento escuchando en {addr} (sin TLS).");
        }
        let salas: Arc<Mutex<HashMap<String, (Peer, Instant)>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let tunnels: Tunnels = Arc::new(Mutex::new(HashMap::new()));
        let tokens: Arc<Mutex<HashMap<String, String>>> = Arc::new(Mutex::new(HashMap::new()));
        let limits = Limits::new();
        loop {
            let Ok((stream, peer)) = listener.accept().await else {
                continue;
            };
            let Some(permit) = limits.enter(peer.ip()) else {
                continue;
            };
            let salas = Arc::clone(&salas);
            let tunnels = Arc::clone(&tunnels);
            let tokens = Arc::clone(&tokens);
            let token = token.clone();
            let limits = Arc::clone(&limits);
            let acceptor = acceptor.clone();
            tokio::spawn(async move {
                let _permit = permit;
                let stream: tls::Stream = match acceptor {
                    Some(acceptor) => match acceptor.accept(stream).await {
                        Ok(stream) => Box::new(stream),
                        Err(_) => return,
                    },
                    None => Box::new(stream),
                };
                let _ = attend(
                    stream,
                    peer,
                    &salas,
                    &tunnels,
                    &tokens,
                    token.as_deref(),
                    &limits,
                )
                .await;
            });
        }
    })
}

async fn attend(
    stream: tls::Stream,
    peer: SocketAddr,
    salas: &Mutex<HashMap<String, (Peer, Instant)>>,
    tunnels: &Tunnels,
    tokens: &Mutex<HashMap<String, String>>,
    expected: Option<&str>,
    limits: &Limits,
) -> io::Result<()> {
    if !limits.allow_request(peer.ip()) {
        let mut stream = stream;
        return respond(
            &mut stream,
            &Response::Error {
                mensaje: "demasiadas peticiones".into(),
            },
        )
        .await;
    }
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    let read = tokio::time::timeout(TIMEOUT, reader.read_line(&mut line)).await;
    let mut stream = reader.into_inner();
    if !matches!(read, Ok(Ok(_))) {
        return Ok(());
    }
    let request = match serde_json::from_str::<Request>(line.trim()) {
        Ok(request) => request,
        Err(e) => {
            return respond(
                &mut stream,
                &Response::Error {
                    mensaje: format!("petición inválida: {e}"),
                },
            )
            .await;
        }
    };
    let response = match request {
        Request::Registro {
            mut sala,
            token: given,
        } => {
            let denied = {
                let mut known = tokens.lock().unwrap_or_else(|e| e.into_inner());
                let current = known.get(&sala.addr);
                if current.is_some_and(|current| !current.is_empty() && current != &given) {
                    true
                } else {
                    known.insert(sala.addr.clone(), given.clone());
                    false
                }
            };
            if denied {
                return respond(
                    &mut stream,
                    &Response::Error {
                        mensaje: "no autorizado".into(),
                    },
                )
                .await;
            }
            sala.locked = !given.is_empty();
            let mut map = salas.lock().unwrap_or_else(|e| e.into_inner());
            map.insert(sala.addr.clone(), (sala, Instant::now()));
            Response::Ok
        }
        Request::Lista { .. } => {
            let mut map = salas.lock().unwrap_or_else(|e| e.into_inner());
            map.retain(|_, (_, seen)| seen.elapsed() < TTL);
            let mut rooms: Vec<Peer> = map.values().map(|(sala, _)| sala.clone()).collect();
            let known = tokens.lock().unwrap_or_else(|e| e.into_inner());
            let pools = tunnels.lock().unwrap_or_else(|e| e.into_inner());
            for room in &mut rooms {
                room.free = pools.get(&room.addr).map_or(0, |pool| pool.len() as u32);
                room.locked = known.get(&room.addr).is_some_and(|token| !token.is_empty());
            }
            drop(known);
            drop(pools);
            rooms.sort_by(|a, b| a.kingdom.cmp(&b.kingdom).then_with(|| a.addr.cmp(&b.addr)));
            Response::Salas { salas: rooms }
        }
        Request::Tunel { sala, token: given } => {
            if !room_allows(tokens, &sala, &given) {
                return respond(
                    &mut stream,
                    &Response::Error {
                        mensaje: "no autorizado".into(),
                    },
                )
                .await;
            }
            remember_room(tokens, &sala, &given);
            // El túnel queda guardado (y abierto) hasta que llegue un cliente.
            respond(&mut stream, &Response::Listo).await?;
            let mut map = tunnels.lock().unwrap_or_else(|e| e.into_inner());
            let pool = map.entry(sala).or_default();
            pool.push(stream);
            if pool.len() > relay::slots() * 2 {
                pool.remove(0);
            }
            return Ok(());
        }
        Request::Jugar { sala, token: given } => {
            if !room_allows(tokens, &sala, &given) {
                return respond(
                    &mut stream,
                    &Response::Error {
                        mensaje: "no autorizado".into(),
                    },
                )
                .await;
            }
            let tunnel = next_tunnel(tunnels, &sala);
            match tunnel {
                Some(mut tunnel) => {
                    respond(&mut stream, &Response::Listo).await?;
                    tokio::io::copy_bidirectional(&mut stream, &mut tunnel).await?;
                    // Ambos extremos pueden ser TLS: cierra con close_notify.
                    let _ = stream.shutdown().await;
                    let _ = tunnel.shutdown().await;
                    return Ok(());
                }
                None => Response::Ocupado,
            }
        }
        Request::Metricas { token: given } => {
            if expected.is_some_and(|expected| expected != given) {
                return respond(
                    &mut stream,
                    &Response::Error {
                        mensaje: "no autorizado".into(),
                    },
                )
                .await;
            }
            Response::Metricas {
                metricas: snapshot(salas, tunnels, tokens, limits),
            }
        }
    };
    respond(&mut stream, &response).await
}

async fn respond(stream: &mut tls::Stream, response: &Response) -> io::Result<()> {
    let mut json = serde_json::to_string(response)?;
    json.push('\n');
    stream.write_all(json.as_bytes()).await?;
    stream.flush().await
}
