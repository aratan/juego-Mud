//! Widget del mapa del mundo: cada sala es un nodo `[x]` unido por
//! corredores `─ │` a sus vecinas. Las salas sin visitar aparecen como `[?]`.

use std::collections::HashSet;

use ratatui::{
    buffer::Buffer,
    layout::{Position, Rect},
    style::{Color, Style, Stylize},
    widgets::Widget,
};

use crate::world::{Direction, World};

/// Ancho de celda del mapa: `[x]` + un carácter de corredor.
const CELL_W: i32 = 4;
/// Alto de celda: fila del nodo + fila del corredor.
const CELL_H: i32 = 2;

/// Alto (contenido + bordes) que necesita el mapa del mundo para no
/// recortarse. `draw` lo usa para darle al panel el espacio justo.
pub fn panel_height(world: &World) -> u16 {
    let mut min_y = i32::MAX;
    let mut max_y = i32::MIN;
    for (_, room) in world.rooms() {
        if let Some((_, y)) = room.pos {
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
    }
    if min_y > max_y {
        return 5;
    }
    (((max_y - min_y) * CELL_H + 1) as u16).saturating_add(2)
}

pub struct MapWidget<'a> {
    pub world: &'a World,
    /// Id de la sala donde está el jugador.
    pub current: &'a str,
    /// Salas ya visitadas.
    pub visited: &'a HashSet<String>,
}

impl Widget for MapWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        // Salas con posición asignada (orden estable por id).
        let rooms: Vec<(String, i32, i32)> = self
            .world
            .rooms()
            .into_iter()
            .filter_map(|(id, r)| r.pos.map(|(x, y)| (id, x, y)))
            .collect();
        if rooms.is_empty() {
            return;
        }

        let min_x = rooms.iter().map(|r| r.1).min().unwrap_or(0);
        let max_x = rooms.iter().map(|r| r.1).max().unwrap_or(0);
        let min_y = rooms.iter().map(|r| r.2).min().unwrap_or(0);
        let max_y = rooms.iter().map(|r| r.2).max().unwrap_or(0);

        let map_w = (max_x - min_x) * CELL_W + 3;
        let map_h = (max_y - min_y) * CELL_H + 1;

        // Centrar el mapa dentro del área (se recorta si no cabe).
        let origin_x = area.x + area.width.saturating_sub(map_w as u16) / 2;
        let origin_y = area.y + area.height.saturating_sub(map_h as u16) / 2;

        // Pinta un carácter respetando los límites del área.
        let mut put = |x: i32, y: i32, ch: char, style: Style| {
            if x < 0 || y < 0 {
                return;
            }
            if x >= area.width as i32 || y >= area.height as i32 {
                return;
            }
            let Some(px) = origin_x.checked_add(x as u16) else {
                return;
            };
            let Some(py) = origin_y.checked_add(y as u16) else {
                return;
            };
            if area.contains(Position::new(px, py)) {
                buf[(px, py)].set_char(ch).set_style(style);
            }
        };

        let bracket = Style::new().fg(Color::DarkGray);
        let corridor = Style::new().fg(Color::DarkGray);
        let here = Style::new().fg(Color::Green).bold();
        let explored = Style::new().fg(Color::Cyan);
        let unknown = Style::new().fg(Color::DarkGray);

        for (id, x, y) in &rooms {
            let nx = (x - min_x) * CELL_W;
            let ny = (y - min_y) * CELL_H;

            // Nodo de la sala.
            let (glyph, glyph_style) = if id == self.current {
                ('@', here)
            } else if self.visited.contains(id.as_str()) {
                ('•', explored)
            } else {
                ('?', unknown)
            };
            put(nx, ny, '[', bracket);
            put(nx + 1, ny, glyph, glyph_style);
            put(nx + 2, ny, ']', bracket);

            // Corredores hacia los vecinos con salida declarada.
            if let Some(room) = self.world.room(id) {
                if room.exits.contains_key(&Direction::East) && x < &max_x {
                    put(nx + 3, ny, '─', corridor);
                }
                if room.exits.contains_key(&Direction::North) && y > &min_y {
                    put(nx + 1, ny + 1, '│', corridor);
                }
                if room.exits.contains_key(&Direction::South) && y < &max_y {
                    put(nx + 1, ny + 1, '│', corridor);
                }
            }
        }
    }
}
