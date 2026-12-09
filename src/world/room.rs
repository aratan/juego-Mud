//! Definición de salas y direcciones.

use std::collections::HashMap;
use std::fmt;

use super::Item;

/// Direcciones de salida entre salas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    North,
    South,
    East,
    West,
    Up,
    Down,
}

impl Direction {
    /// Acepta variantes en español e inglés, así como formas cortas.
    pub fn from_str(s: &str) -> Option<Direction> {
        match s.to_lowercase().as_str() {
            "n" | "north" | "norte" => Some(Direction::North),
            "s" | "south" | "sur" => Some(Direction::South),
            "e" | "east" | "este" => Some(Direction::East),
            "w" | "west" | "oeste" | "o" => Some(Direction::West),
            "u" | "up" | "arriba" => Some(Direction::Up),
            "d" | "down" | "abajo" => Some(Direction::Down),
            _ => None,
        }
    }
}

impl fmt::Display for Direction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Direction::North => "norte",
            Direction::South => "sur",
            Direction::East => "este",
            Direction::West => "oeste",
            Direction::Up => "arriba",
            Direction::Down => "abajo",
        };
        write!(f, "{}", name)
    }
}

/// Una sala del mapa: nombre, descripción, salidas e ítems en el suelo.
#[derive(Debug, Clone)]
pub struct Room {
    pub id: String,
    pub name: String,
    pub description: String,
    pub exits: HashMap<Direction, String>,
    pub items: Vec<Item>,
    /// Posición en la rejilla del mapa (columna, fila); `None` = sin dibujar.
    pub pos: Option<(i32, i32)>,
}

impl Room {
    pub fn new(id: &str, name: &str, description: &str) -> Self {
        Room {
            id: id.to_string(),
            name: name.to_string(),
            description: description.to_string(),
            exits: HashMap::new(),
            items: Vec::new(),
            pos: None,
        }
    }

    /// Fija la posición de la sala en la rejilla del mapa (columna, fila).
    pub fn with_pos(mut self, x: i32, y: i32) -> Self {
        self.pos = Some((x, y));
        self
    }

    /// Añade una salida en la dirección indicada hacia otra sala.
    pub fn exit(&mut self, dir: Direction, target_room_id: &str) {
        self.exits.insert(dir, target_room_id.to_string());
    }

    /// Lista ordenada de salidas (para mostrarlas al jugador).
    pub fn exits_list(&self) -> Vec<Direction> {
        let mut dirs: Vec<Direction> = self.exits.keys().copied().collect();
        // Orden estable y predecible.
        let order = [
            Direction::North,
            Direction::South,
            Direction::East,
            Direction::West,
            Direction::Up,
            Direction::Down,
        ];
        dirs.sort_by_key(|d| order.iter().position(|o| o == d).unwrap_or(99));
        dirs
    }
}
