//! Guardián de sesión: limpieza y guardado del perfil al desconectar.
//!
//! Se ejecuta al soltar la sesión, tanto si el cliente salió por las
//! buenas como si la conexión se cortó a mitad de una escritura.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use tokio::sync::broadcast;

use crate::ui;
use crate::world::{self, social::ChatMessage, World};

use super::db::Db;
use super::fanout;

pub(super) struct SessionGuard {
    world: Arc<Mutex<World>>,
    chat: broadcast::Sender<ChatMessage>,
    db: Option<Arc<Db>>,
    name: String,
    peer: SocketAddr,
}

impl SessionGuard {
    pub(super) fn new(
        world: Arc<Mutex<World>>,
        chat: broadcast::Sender<ChatMessage>,
        db: Option<Arc<Db>>,
        name: String,
        peer: SocketAddr,
    ) -> Self {
        SessionGuard {
            world,
            chat,
            db,
            name,
            peer,
        }
    }
}

impl Drop for SessionGuard {
    fn drop(&mut self) {
        let presence = {
            let mut world = world::lock(&self.world);
            // Las ofertas del mercado mueren con la sesión: los objetos
            // vuelven al vendedor antes de guardar su perfil.
            let canceled = world.market.cancel_seller(&self.name);
            for offer in &canceled {
                world.social.say(
                    "reino",
                    "",
                    &format!(
                        "La oferta #{} de {} se cancela: el vendedor se ha ido.",
                        offer.id, offer.seller
                    ),
                    Some(offer.buyer.clone()),
                );
            }
            if let Some(presence) = world.social.presence_mut(&self.name) {
                for offer in canceled {
                    presence.inventory.push(offer.item);
                }
            }
            let presence = world.social.presence(&self.name).cloned();
            world.social.leave(&self.name);
            presence
        };
        if let (Some(db), Some(presence)) = (&self.db, &presence) {
            if let Err(e) = db.save_stats(
                &presence.name,
                presence.level,
                presence.kills,
                presence.gold,
                &presence.room,
                &presence.inventory,
            ) {
                eprintln!(
                    "SQLite: no se pudo guardar el perfil de {}: {e}",
                    presence.name
                );
            }
        }
        fanout::announce(&self.world, &format!("▸ {} abandona el reino.", self.name));
        fanout::publish(&self.world, &self.chat, &self.db);
        ui::dim(&format!(
            "▸ {} abandona el reino ({})",
            self.name, self.peer
        ));
    }
}
