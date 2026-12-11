//! Ítems recogibles del mundo.

use serde::{Deserialize, Serialize};

use crate::contracts::ItemBonus;

/// Un objeto que el jugador puede recoger, soltar o examinar.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub name: String,
    pub description: String,
    pub value: u32,
    /// Bonus que aporta al recogerlo (None = solo valor/oro).
    pub bonus: Option<ItemBonus>,
}

impl Item {
    pub fn new(name: &str, description: &str, value: u32) -> Self {
        Item {
            name: name.to_string(),
            description: description.to_string(),
            value,
            bonus: None,
        }
    }

    /// Crea un ítem con bonus de combate.
    pub fn with_bonus(name: &str, description: &str, value: u32, bonus: ItemBonus) -> Self {
        Item {
            name: name.to_string(),
            description: description.to_string(),
            value,
            bonus: Some(bonus),
        }
    }
}
