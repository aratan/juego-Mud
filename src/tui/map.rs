//! Widget del mapa del mundo: cada sala es un nodo `[x]` unido por
//! corredores `─ │` a sus vecinas. Sirve tanto para el mundo local como
//! para la foto de una simulación remota.

use std::collections::{HashMap, HashSet};

use ratatui::{
    buffer::Buffer,
    layout::{Position, Rect},
    style::{Color, Style, Stylize},
    widgets::Widget,
};

/// Ancho de celda del mapa: `[x]` + un carácter de corredor.
const CELL_W: i32 = 4;
/// Alto de celda: fila del nodo + fila del corredor.
const CELL_H: i32 = 2;

/// Sala dibujable del mapa.
pub struct Node {
    pub id: String,
    pub x: i32,
    pub y: i32,
    /// Salidas en minúsculas («norte», «este»…).
    pub exits: Vec<String>,
}

/// Alto (contenido + bordes) que necesita el mapa para no recortarse.
pub fn panel_height(rooms: &[Node]) -> u16 {
    let Some(min_y) = rooms.iter().map(|r| r.y).min() else {
        return 5;
    };
    let max_y = rooms.iter().map(|r| r.y).max().unwrap_or(min_y);
    (((max_y - min_y) * CELL_H + 1) as u16).saturating_add(2)
}

pub struct MapWidget<'a> {
    pub rooms: &'a [Node],
    /// Id de la sala donde está el jugador.
    pub current: &'a str,
    /// Salas ya visitadas.
    pub visited: &'a HashSet<String>,
    /// Otros aventureros conectados como (sala, nombre).
    pub others: &'a [(String, String)],
}

/// Leyenda bajo el mapa: reparte «nombre (sala)» en como mucho `max`
/// líneas que quepan en `width`, con «…» si no cabe todo.
pub fn legend(entries: &[String], width: usize, max: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    if width == 0 || max == 0 {
        return lines;
    }

    let mut overflow = false;
    for entry in entries {
        let entry = clip(entry, width);
        let fits = lines
            .last()
            .is_some_and(|line| line.chars().count() + 3 + entry.chars().count() <= width);
        if fits {
            if let Some(line) = lines.last_mut() {
                line.push_str(" · ");
                line.push_str(&entry);
            }
        } else if lines.len() < max {
            lines.push(entry);
        } else {
            overflow = true;
            break;
        }
    }

    if overflow {
        if let Some(last) = lines.last_mut() {
            while last.chars().count() + 1 > width {
                last.pop();
            }
            last.push('…');
        }
    }
    lines
}

/// Recorta una entrada a `width` caracteres con «…».
fn clip(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_string();
    }
    let mut out: String = text.chars().take(width.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Inicial del único aventurero de una sala, o cuántos hay si son varios.
fn company_tag(names: &[&str]) -> char {
    if let [only] = names {
        return only
            .chars()
            .next()
            .map(|c| c.to_ascii_uppercase())
            .unwrap_or('?');
    }
    char::from_digit(names.len().min(9) as u32, 10).unwrap_or('+')
}

impl Widget for MapWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if self.rooms.is_empty() {
            return;
        }

        let min_x = self.rooms.iter().map(|r| r.x).min().unwrap_or(0);
        let max_x = self.rooms.iter().map(|r| r.x).max().unwrap_or(0);
        let min_y = self.rooms.iter().map(|r| r.y).min().unwrap_or(0);
        let max_y = self.rooms.iter().map(|r| r.y).max().unwrap_or(0);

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
        let company_style = Style::new().fg(Color::Yellow).bold();

        // Aventureros agrupados por sala, para no recorrer la lista por nodo.
        let mut by_room: HashMap<&str, Vec<&str>> = HashMap::new();
        for (room, name) in self.others {
            by_room.entry(room.as_str()).or_default().push(name);
        }

        for room in self.rooms {
            let nx = (room.x - min_x) * CELL_W;
            let ny = (room.y - min_y) * CELL_H;

            // Nodo de la sala: tu sala en verde; con gente, su inicial.
            let company = by_room
                .get(room.id.as_str())
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let mine = room.id == self.current;
            let (glyph, glyph_style) = if !company.is_empty() {
                let style = if mine { here } else { company_style };
                (company_tag(company), style)
            } else if mine {
                ('@', here)
            } else if self.visited.contains(&room.id) {
                ('•', explored)
            } else {
                ('?', unknown)
            };
            let bracket_style = if mine { here } else { bracket };
            put(nx, ny, '[', bracket_style);
            put(nx + 1, ny, glyph, glyph_style);
            put(nx + 2, ny, ']', bracket_style);

            // Corredores hacia los vecinos con salida declarada.
            if room.exits.iter().any(|d| d == "este") && room.x < max_x {
                put(nx + 3, ny, '─', corridor);
            }
            if room.exits.iter().any(|d| d == "norte") && room.y > min_y {
                put(nx + 1, ny + 1, '│', corridor);
            }
            if room.exits.iter().any(|d| d == "sur") && room.y < max_y {
                put(nx + 1, ny + 1, '│', corridor);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rooms() -> Vec<Node> {
        vec![
            Node {
                id: "plaza".into(),
                x: 0,
                y: 0,
                exits: vec!["este".into()],
            },
            Node {
                id: "bosque".into(),
                x: 1,
                y: 0,
                exits: vec!["oeste".into()],
            },
        ]
    }

    fn screen(current: &str, others: &[(String, String)]) -> String {
        let rooms = rooms();
        let visited: HashSet<String> = ["plaza".to_string()].into_iter().collect();
        let area = Rect::new(0, 0, 24, 6);
        let mut buf = Buffer::empty(area);
        MapWidget {
            rooms: &rooms,
            current,
            visited: &visited,
            others,
        }
        .render(area, &mut buf);
        buf.content.iter().map(|c| c.symbol()).collect()
    }

    #[test]
    fn cada_aventurero_se_ve_en_su_sala_por_su_inicial() {
        let others = vec![("bosque".to_string(), "Zoe".to_string())];
        assert!(screen("plaza", &others).contains('Z'));
    }

    #[test]
    fn varios_en_una_sala_se_resumen_en_un_numero() {
        let others = vec![
            ("bosque".to_string(), "Ana".to_string()),
            ("bosque".to_string(), "Zoe".to_string()),
        ];
        let text = screen("plaza", &others);
        assert!(text.contains('2'));
        assert!(!text.contains('Z'));
    }

    #[test]
    fn la_leyenda_reparte_nombres_y_marca_lo_que_sobra() {
        let entries = vec![
            "Ana (Plaza)".to_string(),
            "Zoe (Bosque)".to_string(),
            "Ciro (Bosque)".to_string(),
        ];
        let lines = legend(&entries, 22, 2);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], "Ana (Plaza)");
        assert_eq!(lines[1], "Zoe (Bosque)…");
        assert!(legend(&entries, 40, 2)
            .join(" · ")
            .contains("Ciro (Bosque)"));
    }

    #[test]
    fn tu_sala_sigue_marcada_aunque_haya_gente() {
        let others = vec![("plaza".to_string(), "Zoe".to_string())];
        let text = screen("plaza", &others);
        assert!(text.contains('Z'));
        assert!(!text.contains('@'));
    }
}
