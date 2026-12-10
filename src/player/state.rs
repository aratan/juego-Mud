//! El jugador: posición, inventario y stats.

use crate::world::Item;

#[derive(Debug)]
pub struct Player {
    pub name: String,
    pub room: String,
    pub inventory: Vec<Item>,
    pub hp: i32,
    pub max_hp: i32,
    pub strength: i32,
    pub kills: u32,
}

impl Player {
    pub fn new(name: &str, start_room: &str) -> Self {
        Player {
            name: name.to_string(),
            room: start_room.to_string(),
            inventory: Vec::new(),
            hp: 30,
            max_hp: 30,
            strength: 5,
            kills: 0,
        }
    }

    pub fn is_dead(&self) -> bool {
        self.hp <= 0
    }

    pub fn hurt(&mut self, damage: i32) {
        self.hp = (self.hp - damage).max(0);
    }

    /// Busca un ítem del inventario por nombre parcial (sin distinguishing).
    pub fn find_item(&self, query: &str) -> Option<usize> {
        let q = query.to_lowercase();
        self.inventory
            .iter()
            .position(|i| i.name.to_lowercase().contains(&q))
    }

    /// Valor total del oro/valor de los ítems transportados.
    pub fn carried_value(&self) -> u32 {
        self.inventory.iter().map(|i| i.value).sum()
    }
}
