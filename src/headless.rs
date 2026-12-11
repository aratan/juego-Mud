//! Modo servidor sin TUI: deja el reino abierto a clientes remotos.
//!
//! No hay splash, menú, música ni aventurero local. La semilla del mundo
//! se guarda en SQLite (`MUD_DB_FILE`), así que al reiniciar el servidor
//! el reino es el mismo y los perfiles conservan salas que existen.

use std::net::SocketAddr;

use crate::engine::StandaloneWorld;
use crate::net::{db, server};

/// ¿Se pidió el modo servidor? `--servidor`, `--server`, `--sin-tui` o
/// `MUD_HEADLESS=1`.
pub fn enabled() -> bool {
    if let Ok(value) = std::env::var("MUD_HEADLESS") {
        if matches!(value.as_str(), "1" | "true" | "si" | "sí") {
            return true;
        }
    }
    std::env::args().any(|arg| matches!(arg.as_str(), "--servidor" | "--server" | "--sin-tui"))
}

/// Arranca el servidor y no vuelve hasta que el proceso se detenga.
pub fn run() {
    let path = db::path();
    let seed = db::realm_seed(&path, None);

    let addr = match std::env::var("MUD_TCP_ADDR")
        .unwrap_or_else(|_| "0.0.0.0:2323".to_string())
        .parse::<SocketAddr>()
    {
        Ok(addr) => addr,
        Err(e) => {
            eprintln!("MUD_TCP_ADDR no es una dirección válida: {e}");
            std::process::exit(1);
        }
    };

    let realm = StandaloneWorld::generate(seed);
    let server = match server::spawn(realm.world(), realm.ambient(), addr) {
        Ok(server) => server,
        Err(e) => {
            eprintln!("No se pudo abrir {addr}: {e}");
            std::process::exit(1);
        }
    };

    println!("Servidor sin TUI escuchando en {addr}");
    println!(
        "Mundo #{:x} · semilla en {} · Ctrl+C para parar",
        seed,
        path.display()
    );

    // El servidor y el reino viven mientras viva el proceso; aquí solo se
    // espera a que la señal de cierre lo termine.
    let _keep = (server, realm);
    loop {
        std::thread::park();
    }
}
