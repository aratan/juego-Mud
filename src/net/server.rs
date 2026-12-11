//! Servidor TCP del MUD: cada conexión es un aventurero más sobre el
//! mismo mundo generado por el juego local. Usa el mismo registro de
//! comandos que la TUI y delega cada sesión en `session`.
//!
//! Es opcional: si el puerto no se puede abrir, el juego local sigue
//! funcionando sin red.

use std::io;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::net::TcpListener;
use tokio::sync::{broadcast, oneshot};

use crate::ui;
use crate::world::{self, social::ChatMessage, World};

use super::db::Db;
use super::session;
use super::{discovery, fanout, matchmaking, relay};

/// Servidor en marcha. Al soltarlo deja de aceptar conexiones y libera el
/// puerto, para que la siguiente partida pueda abrirlo.
pub struct Server {
    stop: Option<oneshot::Sender<()>>,
    handle: Option<std::thread::JoinHandle<()>>,
    announce_stop: Arc<AtomicBool>,
}

impl Drop for Server {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
        self.announce_stop.store(true, Ordering::Relaxed);
    }
}

/// Arranca el servidor en un hilo con su propio runtime de Tokio.
/// Devuelve error solo si el puerto no se puede reservar.
pub fn spawn(
    world: Arc<Mutex<World>>,
    ambient: broadcast::Sender<String>,
    addr: SocketAddr,
) -> io::Result<Server> {
    let listener = bind(addr)?;
    listener.set_nonblocking(true)?;

    let kingdom = { world::lock(&world).story.kingdom.clone() };
    let db = open_db(&kingdom);
    // El ranking de bajas PvP arranca con lo que ya había en SQLite.
    if let Some(db) = &db {
        match db.ranking(50) {
            Ok(rows) => world::lock(&world).social.seed_ranking(rows),
            Err(e) => eprintln!("SQLite: no se pudo leer el ranking PvP: {e}"),
        }
    }
    let (chat, _) = broadcast::channel(128);

    // Latido P2P: las demás TUI ven esta simulación en el portal.
    let announce_stop = Arc::new(AtomicBool::new(false));
    discovery::announce(addr, &world, Arc::clone(&announce_stop));
    // Emparejamiento opcional para redes distintas (servidor central).
    if let Ok(server) = std::env::var("MUD_MATCHMAKER") {
        if !server.trim().is_empty() {
            matchmaking::register_loop(
                server.clone(),
                addr,
                Arc::clone(&world),
                Arc::clone(&announce_stop),
            );
            // Túneles salientes: el relay entrega clientes sin abrir puerto.
            let local = if addr.ip().is_unspecified() {
                SocketAddr::from(([127, 0, 0, 1], addr.port()))
            } else {
                addr
            };
            relay::host_loop(
                server,
                local,
                discovery::advertised_addr(addr),
                Arc::clone(&announce_stop),
            );
        }
    }

    let (stop, stop_rx) = oneshot::channel();
    let handle = std::thread::spawn(move || {
        let runtime = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(e) => {
                eprintln!("No se pudo crear el runtime TCP: {e}");
                return;
            }
        };
        let served = runtime.block_on(serve(listener, world, ambient, chat, db, stop_rx));
        if let Err(e) = served {
            eprintln!("Servidor TCP detenido: {e}");
        }
    });
    Ok(Server {
        stop: Some(stop),
        handle: Some(handle),
        announce_stop,
    })
}

/// Abre el archivo SQLite (`MUD_DB_FILE`, por defecto `mud.db`). Si falla,
/// la red sigue funcionando sin persistencia.
fn open_db(kingdom: &str) -> Option<Arc<Db>> {
    let path = std::env::var("MUD_DB_FILE").unwrap_or_else(|_| "mud.db".to_string());
    match Db::open(Path::new(&path), kingdom) {
        Ok(db) => {
            ui::dim(&format!(
                "SQLite: perfiles, chat y tratos en {path} (MUD_DB_FILE para cambiarlo)."
            ));
            Some(Arc::new(db))
        }
        Err(e) => {
            ui::dim(&format!(
                "Sin persistencia social: no se pudo abrir {path} ({e})."
            ));
            None
        }
    }
}

/// Reserva el puerto. Al volver al menú el servidor anterior tarda unos
/// milisegundos en soltarlo, así que se reintenta un poco.
fn bind(addr: SocketAddr) -> io::Result<std::net::TcpListener> {
    let mut last = None;
    for _ in 0..20 {
        match std::net::TcpListener::bind(addr) {
            Ok(listener) => return Ok(listener),
            Err(e) => {
                last = Some(e);
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
    Err(last.unwrap_or_else(|| io::Error::other("no se pudo reservar el puerto")))
}

async fn serve(
    listener: std::net::TcpListener,
    world: Arc<Mutex<World>>,
    ambient: broadcast::Sender<String>,
    chat: broadcast::Sender<ChatMessage>,
    db: Option<Arc<Db>>,
    mut stop: oneshot::Receiver<()>,
) -> io::Result<()> {
    let listener = TcpListener::from_std(listener)?;
    // Reparte también lo que se diga en la partida local: sin este latido,
    // el chat de la TUI esperaría a que algún cliente ejecutara un comando.
    let mut ticker = tokio::time::interval(Duration::from_millis(400));
    loop {
        let accepted = tokio::select! {
            _ = &mut stop => return Ok(()),
            _ = ticker.tick() => {
                fanout::publish(&world, &chat, &db);
                continue;
            }
            accepted = listener.accept() => accepted,
        };
        match accepted {
            Ok((socket, peer)) => {
                let world = Arc::clone(&world);
                let ambient = ambient.clone();
                let chat = chat.clone();
                let db = db.clone();
                tokio::spawn(async move {
                    if let Err(e) = session::handle(socket, world, ambient, chat, db, peer).await {
                        eprintln!("Conexión {peer} terminada: {e}");
                    }
                });
            }
            Err(e) => {
                eprintln!("Error aceptando conexión: {e}");
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
        }
    }
}
