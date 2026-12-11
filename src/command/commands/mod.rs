//! Registro de todos los comandos del juego.
//!
//! Para añadir un comando nuevo:
//!   1. Crea un archivo aquí con tu struct e implementación de `Command`.
//!   2. Añádelo al final de `all()`.

pub mod attack;
pub mod buy;
pub mod drop;
pub mod duel;
pub mod examine;
pub mod flee;
pub mod give;
pub mod go;
pub mod help;
pub mod inventory;
pub mod look;
pub mod market;
pub mod mercy;
pub mod offer;
pub mod quests;
pub mod quit;
pub mod ranking;
pub mod say;
pub mod take;
pub mod talk;
pub mod time;
pub mod trade;
pub mod use_item;
pub mod who;
pub mod yield_peace;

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
        Box::new(quests::Quests),
        Box::new(time::Time),
        Box::new(talk::Talk),
        Box::new(say::Say),
        Box::new(say::Shout),
        Box::new(who::Who),
        Box::new(give::Give),
        Box::new(trade::Sell),
        Box::new(buy::Buy),
        Box::new(offer::MakeOffer),
        Box::new(market::Offers),
        Box::new(market::Accept),
        Box::new(market::Reject),
        Box::new(attack::Attack),
        Box::new(yield_peace::Yield),
        Box::new(mercy::Perdon),
        Box::new(ranking::Ranking),
        Box::new(use_item::Use),
        Box::new(flee::Flee),
        Box::new(help::Help),
        Box::new(quit::Quit),
    ]
}
