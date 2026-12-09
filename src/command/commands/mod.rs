//! Registro de todos los comandos del juego.
//!
//! Para añadir un comando nuevo:
//!   1. Crea un archivo aquí con tu struct e implementación de `Command`.
//!   2. Añádelo al final de `all()`.

pub mod attack;
pub mod drop;
pub mod examine;
pub mod go;
pub mod help;
pub mod inventory;
pub mod look;
pub mod quit;
pub mod take;
pub mod talk;
pub mod time;

use crate::command::Command;

/// Devuelve una instancia de cada comando disponible.
pub fn all() -> Vec<Box<dyn Command>> {
    vec![
        Box::new(look::Look),
        Box::new(go::Go),
        Box::new(examine::Examine),
        Box::new(take::Take),
        Box::new(drop::Drop),
        Box::new(inventory::Inventory),
        Box::new(time::Time),
        Box::new(talk::Talk),
        Box::new(attack::Attack),
        Box::new(help::Help),
        Box::new(quit::Quit),
    ]
}
