//! Reparto de los mensajes sociales: a los clientes y a SQLite.
//!
//! Cada sesión, tras ejecutar su comando, publica lo nuevo que haya en
//! `World::social`. Así los clientes inactivos reciben el chat en vivo y
//! el archivo conserva el historial.

use std::sync::{Arc, Mutex};

use tokio::sync::broadcast;

use crate::world::{self, social::ChatMessage, World};

use super::db::Db;

/// Publica en el reino un aviso del sistema.
pub(super) fn announce(world: &Arc<Mutex<World>>, text: &str) {
    let mut world = world::lock(world);
    world.social.say("reino", "", text, None);
}

/// Reparte los mensajes y tratos nuevos que aún no se habían enviado.
/// El mundo marca lo repartido, de modo que cada mensaje sale y se
/// guarda una sola vez aunque haya varias sesiones activas.
pub(super) fn publish(
    world: &Arc<Mutex<World>>,
    chat: &broadcast::Sender<ChatMessage>,
    db: &Option<Arc<Db>>,
) {
    let (messages, trades, duels) = {
        let mut world = world::lock(world);
        (
            world.social.take_chat(),
            world.social.take_trades(),
            world.social.take_duels(),
        )
    };

    for message in &messages {
        if let Some(db) = db {
            if let Err(e) = db.log_chat(message) {
                eprintln!("SQLite: no se pudo guardar el chat: {e}");
            }
        }
        let _ = chat.send(message.clone());
    }
    for trade in &trades {
        if let Some(db) = db {
            if let Err(e) = db.log_trade(trade) {
                eprintln!("SQLite: no se pudo guardar el trato: {e}");
            }
        }
    }
    for duel in &duels {
        if let Some(db) = db {
            if let Err(e) = db.log_duel(&duel.killer, &duel.victim) {
                eprintln!("SQLite: no se pudo guardar la baja PvP: {e}");
            }
        }
    }
}

/// ¿Le importa a este cliente el mensaje?
pub(super) fn relevant(message: &ChatMessage, me: &str, room: &str) -> bool {
    if message.author.eq_ignore_ascii_case(me) {
        return false;
    }
    match &message.to {
        Some(to) => to.eq_ignore_ascii_case(me),
        None => message.room.is_empty() || message.room == room,
    }
}

/// Formatea el mensaje tal y como lo lee el cliente.
pub(super) fn chat_line(message: &ChatMessage) -> String {
    match (&message.to, message.room.is_empty()) {
        (Some(_), _) => format!("[privado] {}: {}", message.author, message.text),
        (None, true) => format!("[grito] {}: {}", message.author, message.text),
        (None, false) => format!("{}: {}", message.author, message.text),
    }
}
