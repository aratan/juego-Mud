//! Foto del reino para clientes que quieren pintar el mapa y el estado.
//!
//! Viaja como una línea JSON después del marcador `@@`; así un cliente TUI
//! puede mostrar exactamente las salas, criaturas y aventureros de la
//! simulación a la que está conectado, sin compartir su mundo local.

use std::io;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use tokio::net::tcp::OwnedWriteHalf;

use crate::player::Player;
use crate::world::{lock, World};

use super::wire;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub seed: u64,
    pub kingdom: String,
    pub clock: String,
    pub weather: String,
    /// Sala que hace de portal en este reino.
    pub portal: String,
    pub rooms: Vec<RoomView>,
    pub players: Vec<PlayerView>,
    pub you: YouView,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomView {
    pub id: String,
    pub name: String,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub exits: Vec<String>,
    pub mobs: Vec<MobView>,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MobView {
    pub name: String,
    pub hp: i32,
    pub hostile: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerView {
    pub name: String,
    pub room: String,
    pub level: u32,
    pub hp: i32,
    pub max_hp: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YouView {
    pub name: String,
    pub room: String,
    pub level: u32,
    pub hp: i32,
    pub max_hp: i32,
    pub gold: u32,
    pub kills: u32,
    pub xp: u32,
    pub xp_to_next: u32,
    pub inventory: Vec<String>,
}

/// Construye la foto del reino desde el mundo compartido y el jugador de
/// la sesión remota.
pub fn build(world: &World, player: &Player) -> Snapshot {
    let rooms = world
        .rooms()
        .into_iter()
        .map(|(id, room)| RoomView {
            id: id.clone(),
            name: room.name.clone(),
            x: room.pos.map(|(x, _)| x),
            y: room.pos.map(|(_, y)| y),
            exits: room.exits_list().iter().map(|d| d.to_string()).collect(),
            mobs: world
                .mobs_in(&id)
                .into_iter()
                .map(|mob| MobView {
                    name: mob.name,
                    hp: mob.hp,
                    hostile: mob.hostile,
                })
                .collect(),
            items: room.items.iter().map(|i| i.name.clone()).collect(),
        })
        .collect();

    let players = world
        .social
        .everyone()
        .into_iter()
        .filter(|p| !p.name.eq_ignore_ascii_case(&player.name))
        .map(|p| {
            let hp = p.effective_hp();
            PlayerView {
                name: p.name,
                room: p.room,
                level: p.level,
                hp,
                max_hp: p.max_hp,
            }
        })
        .collect();

    Snapshot {
        seed: world.seed,
        kingdom: world.story.kingdom.clone(),
        clock: world.clock.to_string(),
        weather: world.weather.to_string(),
        portal: world.portal().to_string(),
        rooms,
        players,
        you: YouView {
            name: player.name.clone(),
            room: player.room.clone(),
            level: player.progression.level,
            hp: player.hp(),
            max_hp: player.max_hp(),
            gold: player.gold(),
            kills: player.kills,
            xp: player.progression.xp,
            xp_to_next: player.progression.xp_to_next(),
            inventory: player.inventory.iter().map(|i| i.name.clone()).collect(),
        },
    }
}

/// Serializa la foto como una sola línea JSON.
pub fn encode(world: &World, player: &Player) -> String {
    serde_json::to_string(&build(world, player)).unwrap_or_else(|_| "{}".to_string())
}

/// Envía la foto al cliente TUI, precedida del marcador `@@`.
pub async fn send(
    writer: &mut OwnedWriteHalf,
    world: &Arc<Mutex<World>>,
    player: &Player,
) -> io::Result<()> {
    let json = encode(&lock(world), player);
    wire::send(writer, &format!("@@{json}")).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::Rng;
    use crate::world::generator;

    #[test]
    fn la_foto_lleva_salas_portal_y_jugador() {
        let mut rng = Rng::seeded(123);
        let mut world = generator::generate(&mut rng);
        let mut player = Player::new("Ana", world.start());
        world.social.sync(&player);
        player.room = world.portal().to_string();

        let snap = build(&world, &player);
        assert_eq!(snap.seed, world.seed);
        assert_eq!(snap.rooms.len(), world.rooms().len());
        assert_eq!(snap.portal, world.portal());
        assert_eq!(snap.you.room, world.portal());
        assert!(snap.rooms.iter().any(|r| r.id == snap.portal));
        assert!(snap.rooms.iter().any(|r| r.x.is_some() && r.y.is_some()));

        let line = encode(&world, &player);
        let back: Snapshot = serde_json::from_str(&line).expect("JSON válido");
        assert_eq!(back.portal, snap.portal);
        assert_eq!(back.you.name, "Ana");
    }
}
