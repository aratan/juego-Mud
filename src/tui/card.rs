//! Tarjeta del reino sobre la crónica: ambiente, exploración y misiones.
//!
//! Antes esta información solo aparecía al escribir «tiempo» o «diario»;
//! aquí está siempre a la vista sin robar sitio a la columna derecha.

use ratatui::{
    layout::Rect,
    style::{Color, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Paragraph},
    Frame,
};

use crate::engine::Game;
use crate::world::quest::{Entry, Kind};
use crate::world::World;

use super::draw::truncate;

/// Alto total de la tarjeta, bordes incluidos: cabecera, cifras, misión
/// principal con sus pasos y dos encargos secundarios.
pub const HEIGHT: u16 = 8;

/// Dibuja la tarjeta del reino en `area`.
pub(super) fn render(f: &mut Frame, game: &Game, world: &World, area: Rect) {
    let dim = Style::new().fg(Color::DarkGray);
    let width = area.width.saturating_sub(2) as usize;

    let hostiles = world.mobs().iter().filter(|m| m.hostile).count();
    let mut lines = vec![
        Line::from(vec![
            Span::styled(
                world.story.kingdom.clone(),
                Style::new().fg(Color::Cyan).bold(),
            ),
            Span::styled(format!(" · {} · {}", world.clock, world.weather), dim),
        ]),
        Line::from(Span::styled(
            format!(
                "Salas {}/{} · {} hostiles · turno {}",
                game.rooms_visited(),
                world.rooms().len(),
                hostiles,
                game.turns()
            ),
            dim,
        )),
    ];

    let entries = game.player().quests.entries();
    lines.extend(main_lines(&entries, width));
    lines.extend(side_lines(&entries, width));

    let paragraph = Paragraph::new(lines).block(Block::bordered().title(" Reino "));
    f.render_widget(paragraph, area);
}

/// Misión principal: avance `hechos/total` y una línea con cada paso
/// marcado (✓ cumplido, ◇ pendiente).
fn main_lines(entries: &[Entry<'_>], width: usize) -> Vec<Line<'static>> {
    let Some(main) = entries.iter().find(|entry| entry.kind == Kind::Main) else {
        return Vec::new();
    };

    let done = main.steps.iter().filter(|(_, done)| *done).count();
    let total = main.steps.len();
    let (mark, color) = if main.done {
        ("✓", Color::Green)
    } else {
        ("★", Color::Magenta)
    };
    let title = truncate(&format!("{mark} {} · {done}/{total}", main.title), width);

    let steps: Vec<String> = main
        .steps
        .iter()
        .map(|(text, done)| format!("{} {text}", if *done { "✓" } else { "◇" }))
        .collect();

    vec![
        Line::from(Span::styled(title, Style::new().fg(color).bold())),
        Line::from(Span::styled(
            truncate(&format!("  {}", steps.join(" · ")), width),
            Style::new().fg(Color::DarkGray),
        )),
    ]
}

/// Una línea por encargo secundario: abierto (◇) o cumplido (✓).
fn side_lines(entries: &[Entry<'_>], width: usize) -> Vec<Line<'static>> {
    let sides: Vec<&Entry<'_>> = entries
        .iter()
        .filter(|entry| entry.kind == Kind::Side)
        .collect();

    if sides.is_empty() {
        return vec![Line::from(Span::styled(
            truncate("Sin encargos secundarios", width),
            Style::new().fg(Color::DarkGray),
        ))];
    }

    sides
        .into_iter()
        .map(|entry| {
            let (mark, color) = if entry.done {
                ("✓", Color::Green)
            } else {
                ("◇", Color::Yellow)
            };
            let text = match &entry.objective {
                Some(goal) => format!("{mark} {} · {goal}", entry.title),
                None => format!("{mark} {}", entry.title),
            };
            Line::from(Span::styled(truncate(&text, width), Style::new().fg(color)))
        })
        .collect()
}
