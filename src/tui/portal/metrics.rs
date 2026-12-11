//! Panel F4: ocupación del relay por sala y actividad por IP.

use ratatui::{
    layout::Rect,
    style::{Color, Style, Stylize},
    text::Line,
    widgets::{Block, Clear, Paragraph},
    Frame,
};

use super::Menu;

pub(super) fn render(f: &mut Frame, menu: &Menu, area: Rect) {
    let width = area.width.saturating_sub(4).clamp(30, 96);
    let height = area.height.saturating_sub(2).min(18);
    let popup = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    let mut lines = vec![Line::from(ratatui::text::Span::styled(
        "Ocupación del relay",
        Style::new().fg(Color::Cyan).bold(),
    ))];
    match &menu.metrics {
        None => lines.push(Line::from(ratatui::text::Span::styled(
            "Sin métricas: define MUD_MATCHMAKER.",
            Style::new().fg(Color::DarkGray),
        ))),
        Some(metrics) => {
            if metrics.salas.is_empty() {
                lines.push(Line::from("No hay salas registradas."));
            }
            for room in &metrics.salas {
                lines.push(Line::from(format!(
                    " {} · {} · {} jug. · {} túneles libres{}",
                    room.kingdom,
                    room.addr,
                    room.players,
                    room.free,
                    if room.locked { " · con token" } else { "" }
                )));
            }
            lines.push(Line::from(""));
            lines.push(Line::from(ratatui::text::Span::styled(
                "Conexiones / peticiones por IP",
                Style::new().fg(Color::Cyan).bold(),
            )));
            if metrics.ips.is_empty() {
                lines.push(Line::from(" Sin actividad reciente."));
            }
            for ip in metrics.ips.iter().take(6) {
                lines.push(Line::from(format!(
                    " {} · {} conex. · {} pet.",
                    ip.ip, ip.connections, ip.requests
                )));
            }
        }
    }
    lines.push(Line::from(""));
    lines.push(Line::from(ratatui::text::Span::styled(
        "F4 volver",
        Style::new().fg(Color::DarkGray),
    )));
    let block = Block::bordered().title(" Portal del Reino · ocupación ");
    f.render_widget(Clear, popup);
    f.render_widget(Paragraph::new(lines).block(block), popup);
}
