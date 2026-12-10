//! mud-rs — un MUD modular con TUI en Rust.
//!
//! Estructura de módulos:
//!   world   → mapa del juego: salas, ítems, mobs, reloj, clima e historia
//!   player  → estado del jugador (posición, inventario, vida)
//!   command → parser de entrada + registro de comandos
//!   engine  → lógica del juego, mundo compartido y simulación
//!   tui     → interfaz de terminal (ratatui): splash, crónica, estado y mapa
//!   ui      → encolado de mensajes con estilo (los consume la TUI)
//!   ai      → cliente de IA local + prompts con personalidad/clima/hora
//!   net     → servidor TCP opcional para aventureros remotos
//!   util    → utilidades diversas (generador aleatorio)

mod ai;
mod command;
mod contracts;
mod engine;
mod net;
mod player;
mod tui;
mod ui;
mod util;
mod world;

use std::net::SocketAddr;

fn main() {
    // La música suena desde el splash y sigue durante la partida: hay
    // que conservar el reproductor hasta el final.
    let _audio = tui::splash::play_music();
    let _ = tui::splash::run();

    let mut game = engine::Game::new();
    start_network(&game);

    if let Err(e) = tui::run(&mut game) {
        eprintln!("Error de terminal: {e}");
    }
}

/// Arranca el servidor TCP opcional. Si el puerto no está disponible, el
/// juego local continúa sin red.
fn start_network(game: &engine::Game) {
    if std::env::args().any(|a| a == "--sin-red" || a == "--no-net") {
        ui::dim("Servidor TCP desactivado por línea de comandos.");
        return;
    }

    let configured = std::env::var("MUD_TCP_ADDR").unwrap_or_else(|_| "0.0.0.0:2323".to_string());
    let addr = match configured.parse::<SocketAddr>() {
        Ok(addr) => addr,
        Err(_) => {
            ui::error(&format!(
                "MUD_TCP_ADDR no es una dirección válida: «{}».",
                configured
            ));
            return;
        }
    };

    match net::server::spawn(game.world_handle(), game.ambient_handle(), addr) {
        Ok(()) => ui::dim(&format!(
            "Servidor TCP escuchando en {addr} (MUD_TCP_ADDR para cambiarlo, --sin-red para desactivarlo)."
        )),
        Err(e) => ui::dim(&format!(
            "Sin red: no se pudo abrir {addr} ({e}). La partida local sigue disponible."
        )),
    }
}
