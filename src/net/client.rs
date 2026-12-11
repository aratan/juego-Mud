//! Cliente TCP/TLS mínimo para que la TUI juegue contra otra simulación.
//!
//! El servidor habla el mismo protocolo de líneas que un cliente `nc`; este
//! módulo solo envía comandos y entrega las líneas recibidas. La foto del
//! reino (`@@...`) la interpreta el motor.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc as async_mpsc;

use super::tls;

/// Marca interna de fin de conexión.
pub const CLOSED: &str = "\u{0}cierre";
/// Prefijo de una foto del reino.
pub const SNAPSHOT_PREFIX: &str = "@@";

pub struct Client {
    tx: async_mpsc::UnboundedSender<String>,
    rx: mpsc::Receiver<String>,
    closed: Arc<AtomicBool>,
}

impl Client {
    /// Conecta, envía el nombre y arranca las tareas de lectura/escritura.
    pub fn connect(addr: &str, name: &str) -> io::Result<Client> {
        Self::spawn(addr, None, name)
    }

    /// Entra por el relay (para servidores detrás de NAT).
    pub fn connect_relay(relay: &str, sala: &str, name: &str) -> io::Result<Client> {
        Self::spawn(relay, Some(sala.to_string()), name)
    }

    fn spawn(addr: &str, room: Option<String>, name: &str) -> io::Result<Client> {
        let (tx, mut outbox) = async_mpsc::unbounded_channel::<String>();
        let (inbox, rx) = mpsc::channel::<String>();
        let (ready_tx, ready_rx) = mpsc::channel::<io::Result<()>>();
        let closed = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&closed);
        let addr = addr.to_string();
        let name = name.to_string();

        thread::spawn(move || {
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                let _ = ready_tx.send(Err(io::Error::other("sin runtime de red")));
                return;
            };
            runtime.block_on(async move {
                let mut stream = match room {
                    Some(room) => match super::relay::join(&addr, &room).await {
                        Ok(stream) => stream,
                        Err(e) => {
                            let _ = ready_tx.send(Err(e));
                            return;
                        }
                    },
                    None => match tls::connect(&addr).await {
                        Ok(stream) => stream,
                        Err(e) => {
                            let _ = ready_tx.send(Err(e));
                            return;
                        }
                    },
                };
                if stream
                    .write_all(format!("{name}\n").as_bytes())
                    .await
                    .is_err()
                {
                    let _ = ready_tx.send(Err(io::Error::other("no se pudo saludar")));
                    return;
                }
                let _ = ready_tx.send(Ok(()));
                let (read_half, mut write_half) = tokio::io::split(stream);
                tokio::spawn(async move {
                    while let Some(line) = outbox.recv().await {
                        if write_half
                            .write_all(format!("{line}\n").as_bytes())
                            .await
                            .is_err()
                        {
                            break;
                        }
                        let _ = write_half.flush().await;
                    }
                });
                let mut lines = BufReader::new(read_half).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    if inbox.send(line).is_err() {
                        break;
                    }
                }
                flag.store(true, Ordering::Relaxed);
                let _ = inbox.send(CLOSED.to_string());
            });
        });

        match ready_rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(())) => Ok(Client { tx, rx, closed }),
            Ok(Err(e)) => Err(e),
            Err(_) => Err(io::Error::other("tiempo de conexión agotado")),
        }
    }

    pub fn send(&self, line: &str) {
        let _ = self.tx.send(line.to_string());
    }

    /// Espera una línea como máximo `wait`.
    pub fn recv_timeout(&self, wait: Duration) -> Option<String> {
        self.rx.recv_timeout(wait).ok()
    }

    /// Líneas ya disponibles y si la conexión se ha cerrado.
    pub fn drain(&self) -> (Vec<String>, bool) {
        let mut lines = Vec::new();
        while let Ok(line) = self.rx.try_recv() {
            lines.push(line);
        }
        (lines, self.closed.load(Ordering::Relaxed))
    }
}
