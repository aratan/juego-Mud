//! Criaturas del mundo (PNJ amistosos y enemigos).

use serde::{Deserialize, Serialize};

use super::Item;

/// Un mob: PNJ con el que hablar o enemigo al que atacar.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mob {
    pub id: String,
    pub name: String,
    pub description: String,
    pub room_id: String,
    pub hp: i32,
    pub max_hp: i32,
    pub attack: i32,
    pub strength: i32,
    /// `true` = enemigo; `false` = PNJ amistoso.
    pub hostile: bool,
    /// `true` = sigue al jugador entre salas en vez de quedarse quieto.
    pub pursues: bool,
    /// Rasgo de personalidad para la IA (temperamento, manías…).
    pub personality: String,
    /// Frase que dice el PNJ cuando le hablas.
    pub greeting: String,
    /// Botín que suelta al morir.
    pub drops: Option<Item>,
}

impl Mob {
    pub fn new(id: &str, name: &str, description: &str, room_id: &str) -> Self {
        Mob {
            id: id.to_string(),
            name: name.to_string(),
            description: description.to_string(),
            room_id: room_id.to_string(),
            hp: 10,
            max_hp: 10,
            attack: 1,
            strength: 3,
            hostile: false,
            pursues: false,
            personality: "misterioso y de pocas palabras".to_string(),
            greeting: "…asiente en silencio.".to_string(),
            drops: None,
        }
    }

    pub fn with_stats(mut self, hp: i32, attack: i32, strength: i32, hostile: bool) -> Self {
        self.max_hp = hp;
        self.hp = hp;
        self.attack = attack;
        self.strength = strength;
        self.hostile = hostile;
        self
    }

    pub fn greeting(mut self, text: &str) -> Self {
        self.greeting = text.to_string();
        self
    }

    /// Marca al mob como perseguidor: irá tras el jugador sala a sala.
    pub fn pursuer(mut self) -> Self {
        self.pursues = true;
        self
    }

    /// Fija la personalidad usada por la IA al hablar o interactuar.
    pub fn personality(mut self, text: &str) -> Self {
        self.personality = text.to_string();
        self
    }

    pub fn drops(mut self, item: Item) -> Self {
        self.drops = Some(item);
        self
    }

    pub fn is_alive(&self) -> bool {
        self.hp > 0
    }
}
