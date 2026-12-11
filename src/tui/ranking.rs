//! Ventana flotante con el ranking de bajas PvP.

use std::time::{Duration, Instant};

use ratatui::{
    layout::Rect,
    style::{Color, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Clear, Paragraph},
    Frame,
};

use crate::world::World;

/// Cuánto tiempo se queda el ranking en pantalla.
pub const LINGER: Duration = Duration::from_secs(2);

/// ¿El jugador pidió el ranking? Reutiliza los nombres del comando.
pub fn is_ranking(verb: &str) -> bool {
    crate::command::commands::ranking::matches(verb)
}

/// ¿Sigue dentro de su tiempo la ventana?
pub fn visible(until: Option<Instant>, now: Instant) -> bool {
    until.is_some_and(|deadline| now < deadline)
}

/// Dibuja el ranking centrado sobre la interfaz; no altera el diseño.
pub fn render(f: &mut Frame, world: &World, me: &str, area: Rect) {
    let rows = world.social.ranking(10);
    let width = area.width.saturating_sub(4).clamp(22, 46).min(area.width);
    let height = (rows.len() as u16 + 2).clamp(3, area.height.max(3));
    let x = area.x + (area.width.saturating_sub(width)) / 2;
    let y = area.y + (area.height.saturating_sub(height)) / 2;
    let popup = Rect::new(x, y, width, height);

    // Tapa lo que haya debajo para que la ventana se lea limpia.
    f.render_widget(Clear, popup);
    let block = Block::bordered()
        .title(" Ranking PvP ")
        .border_style(Style::new().fg(Color::Cyan).bold());
    f.render_widget(Paragraph::new(lines(&rows, me)).block(block), popup);
}

/// Filas del ranking, con el jugador local resaltado.
fn lines(rows: &[(String, u32)], me: &str) -> Vec<Line<'static>> {
    if rows.is_empty() {
        return vec![Line::from(Span::styled(
            "Todavía no hay bajas PvP.",
            Style::new().fg(Color::DarkGray),
        ))];
    }

    rows.iter()
        .enumerate()
        .map(|(i, (name, kills))| {
            let suffix = if *kills == 1 { "baja" } else { "bajas" };
            let mine = name.eq_ignore_ascii_case(me);
            let style = if mine {
                Style::new().fg(Color::Yellow).bold()
            } else {
                Style::new().fg(Color::White)
            };
            Line::from(vec![
                Span::styled(format!(" {}. ", i + 1), Style::new().fg(Color::DarkGray)),
                Span::styled(name.clone(), style),
                Span::styled(
                    format!(" — {kills} {suffix}{}", if mine { " (tú)" } else { "" }),
                    Style::new().fg(Color::DarkGray),
                ),
            ])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> Vec<(String, u32)> {
        vec![("Ana".into(), 3), ("Bob".into(), 1)]
    }

    fn plain(lines: &[Line<'_>]) -> Vec<String> {
        lines
            .iter()
            .map(|line| {
                line.spans
                    .iter()
                    .map(|span| span.content.as_ref())
                    .collect::<String>()
            })
            .collect()
    }

    #[test]
    fn muestra_las_bajas_y_marca_al_jugador() {
        let text = plain(&lines(&rows(), "Ana"));
        assert_eq!(text[0], " 1. Ana — 3 bajas (tú)");
        assert_eq!(text[1], " 2. Bob — 1 baja");
    }

    #[test]
    fn sin_bajas_lo_dice() {
        let text = plain(&lines(&[], "Ana"));
        assert_eq!(text, vec!["Todavía no hay bajas PvP."]);
    }

    #[test]
    fn la_ventana_caduca_a_los_dos_segundos() {
        let now = Instant::now();
        assert!(visible(Some(now + LINGER), now));
        assert!(!visible(Some(now), now + Duration::from_millis(1)));
        assert!(!visible(None, now));
    }
}
