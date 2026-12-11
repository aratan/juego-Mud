//! Relay de datos para servidores sin puerto abierto (detrás de NAT).
//!
//! El servidor abre varios túneles **salientes** hacia el emparejador y
//! conecta cada uno a su propia sesión local del MUD. El emparejador
//! guarda esos túneles y, cuando llega un cliente, le entrega uno y copia
//! bytes en ambos sentidos. Con TLS el cifrado llega hasta el relay y los
//! tokens no viajan en claro.

use std::io;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::tls;

/// Túneles simultáneos por defecto (MUD_RELAY_SLOTS lo cambia).
const DEFAULT_SLOTS: usize = 4;

/// Túneles que mantiene cada simulación, entre 1 y 32.
pub fn slots() -> usize {
    std::env::var("MUD_RELAY_SLOTS")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(DEFAULT_SLOTS)
        .clamp(1, 32)
}

/// Handshake de los túneles (mismo puerto que el emparejador).
#[derive(Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum TunnelRequest {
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
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum TunnelResponse {
    Listo,
    Ocupado,
    Error { mensaje: String },
}

/// Mantiene `slots()` túneles abiertos hacia el relay.
pub fn host_loop(relay: String, local: SocketAddr, sala: String, stop: Arc<AtomicBool>) {
    for _ in 0..slots() {
        let relay = relay.clone();
        let sala = sala.clone();
        let stop = Arc::clone(&stop);
        thread::spawn(move || {
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            runtime.block_on(async move {
                let mut warned = false;
                while !stop.load(Ordering::Relaxed) {
                    if let Err(e) = run_tunnel(&relay, local, &sala).await {
                        if !warned && e.kind() != io::ErrorKind::UnexpectedEof {
                            eprintln!("Túnel al relay: {e}");
                            warned = true;
                        }
                        tokio::time::sleep(Duration::from_millis(600)).await;
                    }
                }
            });
        });
    }
}

async fn run_tunnel(relay: &str, local: SocketAddr, sala: &str) -> io::Result<()> {
    let mut control = tls::connect(relay).await?;
    let text = serde_json::to_string(&TunnelRequest::Tunel {
        sala: sala.to_string(),
        token: token(),
    })
    .map_err(io::Error::other)?;
    control.write_all(format!("{text}\n").as_bytes()).await?;
    control.flush().await?;
    let response = read_line(&mut control).await?;
    if !matches!(
        serde_json::from_str::<TunnelResponse>(&response),
        Ok(TunnelResponse::Listo)
    ) {
        return Err(io::Error::other("el relay no aceptó el túnel"));
    }

    let mut local = TcpStream::connect(local).await?;
    local.set_nodelay(true)?;
    tokio::io::copy_bidirectional(&mut control, &mut local).await?;
    // Cierre ordenado: close_notify hacia el relay y FIN hacia la sesión.
    let _ = control.shutdown().await;
    let _ = local.shutdown().await;
    Ok(())
}

/// Conecta al relay y pide un túnel libre de la sala. Devuelve el socket
/// ya listo para hablar el protocolo normal del MUD.
pub async fn join(relay: &str, sala: &str) -> io::Result<tls::Stream> {
    let mut stream = tls::connect(relay).await?;
    let text = serde_json::to_string(&TunnelRequest::Jugar {
        sala: sala.to_string(),
        token: token(),
    })
    .map_err(io::Error::other)?;
    stream.write_all(format!("{text}\n").as_bytes()).await?;
    stream.flush().await?;
    let line = read_line(&mut stream).await?;
    match serde_json::from_str::<TunnelResponse>(&line) {
        Ok(TunnelResponse::Listo) => Ok(stream),
        Ok(TunnelResponse::Ocupado) => Err(io::Error::other("el relay está ocupado")),
        Ok(TunnelResponse::Error { mensaje }) => Err(io::Error::other(mensaje)),
        Err(e) => Err(io::Error::other(format!(
            "respuesta del relay inválida: {e}"
        ))),
    }
}

/// Lee una línea ASCII sin adelantarse (el túnel no debe perder bytes).
async fn read_line<R: tokio::io::AsyncRead + Unpin>(stream: &mut R) -> io::Result<String> {
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        stream.read_exact(&mut byte).await?;
        if byte[0] == b'\n' {
            break;
        }
        line.push(byte[0]);
        if line.len() > 4096 {
            return Err(io::Error::other("respuesta del relay demasiado larga"));
        }
    }
    String::from_utf8(line).map_err(io::Error::other)
}

fn token() -> String {
    std::env::var("MUD_ROOM_TOKEN").unwrap_or_default()
}
