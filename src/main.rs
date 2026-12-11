//! mud-rs — un MUD modular con TUI en Rust.
//!
//! Estructura de módulos:
//!   world   → mapa del juego: salas, ítems, mobs, reloj, clima e historia
//!   player  → estado del jugador (posición, inventario, vida)
//!   command → parser de entrada + registro de comandos
//!   engine  → lógica del juego, mundo compartido y simulación
//!   save    → guardado y carga de partidas
//!   tui     → interfaz de terminal (ratatui): splash, menú, crónica, estado y mapa
//!   ui      → encolado de mensajes con estilo (los consume la TUI)
//!   ai      → cliente de IA local + prompts con personalidad/clima/hora
//!   net     → servidor TCP opcional para aventureros remotos
//!   util    → utilidades diversas (generador aleatorio)

mod ai;
mod command;
mod contracts;
mod engine;
mod headless;
mod net;
mod player;
mod save;
mod sprite;
mod tui;
mod ui;
mod util;
mod world;

use std::net::SocketAddr;

fn main() {
    // Modo emparejador: punto de encuentro para simulaciones de otras redes.
    if std::env::args().any(|a| a == "--emparejamiento" || a == "--relay") {
        let addr = std::env::var("MUD_MATCH_BIND").unwrap_or_else(|_| "0.0.0.0:24000".to_string());
        let token = std::env::var("MUD_MATCH_TOKEN")
            .ok()
            .filter(|value| !value.trim().is_empty());
        if let Err(e) = net::matchmaking::run(&addr, token) {
            eprintln!("Emparejamiento detenido: {e}");
        }
        return;
    }

    // Diagnóstico del descubrimiento: escucha unos segundos y lista lo visto.
    if std::env::args().any(|a| a == "--descubrir") {
        match net::discovery::Discovery::start() {
            Ok(discovery) => {
                std::thread::sleep(std::time::Duration::from_secs(3));
                for peer in discovery.peers() {
                    println!(
                        "{}\t{}\t{}\t{}",
                        peer.kingdom, peer.addr, peer.seed, peer.players
                    );
                }
            }
            Err(e) => eprintln!("Sin descubrimiento: {e}"),
        }
        return;
    }

    // Modo servidor: sin TUI, sin menú y sin jugador local.
    if headless::enabled() {
        headless::run();
        return;
    }

    // La música suena desde el splash y sigue durante la partida: hay
    // que conservar el reproductor hasta el final.
    let _audio = tui::splash::play_music();

    // Orden de arranque: splash animado → menú → partida. Si el splash
    // falla (terminal sin TTY), se avisa y se sigue al menú.
    if let Err(e) = tui::splash::run() {
        eprintln!("Aviso: no se pudo mostrar el splash ({e}).");
    }

    // Descubrimiento P2P: se mantiene vivo entre partidas y menús. Si el
    // puerto UDP no está disponible, el portal sigue usando direcciones.
    let discovery = match net::discovery::Discovery::start() {
        Ok(discovery) => Some(discovery),
        Err(e) => {
            eprintln!("Aviso: sin descubrimiento automático de simulaciones ({e}).");
            None
        }
    };

    loop {
        let Some(mut game) = start_game() else {
            return;
        };
        if let Some(discovery) = &discovery {
            game.set_discovery(discovery.clone());
        }

        // Un solo reino: la semilla de esta partida queda guardada en
        // SQLite para que el servidor (y la próxima TUI) usen el mismo
        // mundo, el mismo mapa y las mismas salas.
        if let Err(e) = net::db::save_world_seed(&net::db::path(), game.seed()) {
            eprintln!("Aviso: no se pudo guardar la semilla del reino: {e}");
        }

        // El servidor TCP vive lo que vive la partida: al volver al menú
        // se cierra y libera el puerto para la siguiente.
        let server = start_network(&mut game);

        if let Err(e) = tui::run(&mut game) {
            eprintln!("Error de terminal: {e}");
            return;
        }
        drop(server);

        // Récords de la partida, haya terminado como haya terminado:
        // nivel, bajas y salas alimentan el panel del menú.
        let stats = game.report();
        save::records::record(&stats, game.ending() == Some(contracts::Ending::Victory));

        // Solo hay epílogo si la partida terminó por muerte o victoria.
        // Si el jugador escribió «salir», se cierra el juego.
        if game.ending().is_none() {
            return;
        }
        match tui::epilogue::run(&game) {
            Ok(tui::epilogue::Action::Menu) => {}
            _ => return,
        }
    }
}

/// Menú de arranque: nueva partida (con o sin semilla), continuar la
/// guardada o salir.
fn start_game() -> Option<engine::Game> {
    let choice = match tui::menu::run() {
        Ok(choice) => choice,
        Err(e) => {
            eprintln!("Error de terminal en el menú: {e}");
            return None;
        }
    };

    Some(match choice {
        None => return None,
        Some(tui::menu::Start::New(seed)) => {
            // La semilla elegida (o la del reino ya existente) manda.
            let seed = net::db::realm_seed(&net::db::path(), seed);
            engine::Game::with_seed(Some(seed))
        }
        Some(tui::menu::Start::Continue) => match engine::Game::resume() {
            Ok(game) => game,
            Err(e) => {
                ui::error(&format!(
                    "No se pudo cargar la partida ({e}). Empiezas una nueva."
                ));
                engine::Game::new()
            }
        },
    })
}

/// Arranca el servidor TCP opcional. Si el puerto no está disponible, el
/// juego local continúa sin red.
fn start_network(game: &mut engine::Game) -> Option<net::server::Server> {
    if std::env::args().any(|a| a == "--sin-red" || a == "--no-net") {
        ui::dim("Servidor TCP desactivado por línea de comandos.");
        return None;
    }

    let configured = std::env::var("MUD_TCP_ADDR").unwrap_or_else(|_| "0.0.0.0:2323".to_string());
    let addr = match configured.parse::<SocketAddr>() {
        Ok(addr) => addr,
        Err(_) => {
            ui::error(&format!(
                "MUD_TCP_ADDR no es una dirección válida: «{}».",
                configured
            ));
            return None;
        }
    };

    match net::server::spawn(game.world_handle(), game.ambient_handle(), addr) {
        Ok(server) => {
            // El portal entra por defecto en esta misma simulación; con
            // MUD_REMOTE_ADDR se puede apuntar a cualquier otro servidor.
            // 0.0.0.0 no es una dirección de conexión: se usa loopback.
            let local = if addr.ip().is_unspecified() {
                SocketAddr::from(([127, 0, 0, 1], addr.port()))
            } else {
                addr
            };
            game.set_remote_addr(local.to_string());
            ui::dim(&format!(
                "Servidor TCP escuchando en {addr} (MUD_TCP_ADDR para cambiarlo, --sin-red para desactivarlo, MUD_REMOTE_ADDR para conectar el portal a otro servidor)."
            ));
            Some(server)
        }
        Err(e) => {
            ui::dim(&format!(
                "Sin red: no se pudo abrir {addr} ({e}). La partida local sigue disponible."
            ));
            None
        }
    }
}
