//! Paneles de mapa y línea de entrada.

use std::collections::HashSet;

use ratatui::{
    layout::Rect,
    style::{Color, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Paragraph},
    Frame,
};

use super::app::App;
use super::map::{self, MapWidget};
use crate::engine::Game;

/// Panel del mapa del mundo, con los aventureros conectados y su leyenda.
pub(super) fn render_map(
    f: &mut Frame,
    rooms: &[map::Node],
    visited: &HashSet<String>,
    current: &str,
    others: &[(String, String)],
    legend: &[String],
    area: Rect,
) {
    let widget = MapWidget {
        rooms,
        current,
        visited,
        others,
    };
    let title = if others.is_empty() {
        " Mapa "
    } else {
        " Mapa · iniciales de aventureros "
    };
    let block = Block::bordered().title(title);
    // El widget se limita al interior: si no, sus corredores tapan el borde.
    let inner = block.inner(area);
    f.render_widget(block, area);
    if legend.is_empty() {
        f.render_widget(widget, inner);
        return;
    }

    // El mapa se queda con el resto; la leyenda ocupa las últimas líneas.
    let shown = (legend.len() as u16).min(inner.height);
    let map_area = Rect::new(inner.x, inner.y, inner.width, inner.height - shown);
    let legend_area = Rect::new(inner.x, inner.y + inner.height - shown, inner.width, shown);
    f.render_widget(widget, map_area);
    let lines: Vec<Line> = legend
        .iter()
        .map(|entry| Line::from(Span::styled(entry.clone(), Style::new().fg(Color::Yellow))))
        .collect();
    f.render_widget(Paragraph::new(lines), legend_area);
}

/// Línea de entrada del jugador con su pista de teclas.
pub(super) fn render_input(f: &mut Frame, app: &App, game: &Game, area: Rect) {
    let prompt = Span::styled(" » ", Style::new().fg(Color::Cyan).bold());

    let input_line = if game.finished() {
        Line::from(vec![
            prompt,
            Span::styled(
                "Partida terminada — pulsa Intro o Ctrl+C para salir",
                Style::new().fg(Color::DarkGray),
            ),
        ])
    } else {
        Line::from(vec![
            prompt,
            Span::raw(app.input.clone()),
            // Cursor de bloque.
            Span::styled(" ", Style::new().bg(Color::Gray)),
        ])
    };

    // En terminales estrechas se acorta la pista para que no se corte.
    let hint_text = if area.width < 74 {
        "Intro: enviar · Esc: limpiar · Ctrl+C: salir"
    } else {
        "Intro: enviar · Esc: limpiar · ↑/↓ y PgUp/PgDn: historial · Ctrl+C: salir"
    };
    let hint = Line::from(Span::styled(hint_text, Style::new().fg(Color::DarkGray)));

    f.render_widget(
        Paragraph::new(vec![input_line, hint]).block(Block::bordered()),
        area,
    );
}
