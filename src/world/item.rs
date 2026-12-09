//! Ítems recogibles del mundo.

/// Un objeto que el jugador puede recoger, soltar o examinar.
#[derive(Debug, Clone)]
pub struct Item {
    pub name: String,
    pub description: String,
    pub value: u32,
}

impl Item {
    pub fn new(name: &str, description: &str, value: u32) -> Self {
        Item {
            name: name.to_string(),
            description: description.to_string(),
            value,
        }
    }
}
