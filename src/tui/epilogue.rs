//! Epílogo: resumen de la partida al morir o ganar, y vuelta al menú.

use std::io::{self, IsTerminal};
use std::time::Duration;

use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Alignment, Constraint, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
    Terminal,
};

use crate::contracts::{Ending, RunStats};
use crate::engine::Game;

/// Qué hacer al cerrar el epílogo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Menu,
    Quit,
}

/// Muestra el resumen final. Sin terminal interactiva no hay nada que
/// leer, así que se sale.
pub fn run(game: &Game) -> io::Result<Action> {
    if !io::stdout().is_terminal() {
        return Ok(Action::Quit);
    }

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout))?;

    let result = run_epilogue(&mut terminal, game);

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    result
}

fn run_epilogue(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    game: &Game,
) -> io::Result<Action> {
    let stats = game.report();
    let ending = game.ending().unwrap_or(Ending::Death);
    let mut selected = 0usize;

    loop {
        terminal.draw(|f| draw(f, &stats, ending, selected))?;

        if !event::poll(Duration::from_millis(120))? {
            continue;
        }
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }

        match key.code {
            KeyCode::Up | KeyCode::Down | KeyCode::Char('j') | KeyCode::Char('k') => {
                selected = (selected + 1) % 2;
            }
            KeyCode::Esc | KeyCode::Char('q') => return Ok(Action::Quit),
            KeyCode::Enter => {
                return Ok(if selected == 0 {
                    Action::Menu
                } else {
                    Action::Quit
                })
            }
            _ => {}
        }
    }
}

fn draw(f: &mut ratatui::Frame, stats: &RunStats, ending: Ending, selected: usize) {
    let area = f.area();
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::Rgb(75, 75, 95)))
        .title(Span::styled(
            " ◈ FIN DE LA PARTIDA ",
            Style::default()
                .fg(Color::Rgb(180, 140, 255))
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let (title, color) = match ending {
        Ending::Victory => ("✦  VICTORIA", Color::Rgb(245, 200, 80)),
        Ending::Death => ("☠  HAS CAÍDO", Color::Rgb(220, 70, 80)),
    };

    let mut lines = vec![
        Line::from(Span::styled(
            title,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            flavor(ending),
            Style::default().fg(Color::Rgb(170, 170, 190)),
        )),
        Line::from(""),
    ];

    // Todas las filas se rellenan al mismo ancho: al centrar el párrafo,
    // la columna de valores queda alineada en vez de escalonada.
    let rows = stat_lines(stats, ending);
    let label_width = 12;
    let value_width = rows
        .iter()
        .map(|(_, value)| value.chars().count())
        .max()
        .unwrap_or(0);
    for (label, value) in rows {
        lines.push(Line::from(vec![
            Span::styled(
                format!("{label:<label_width$}"),
                Style::default().fg(Color::Rgb(110, 110, 130)),
            ),
            Span::styled(
                format!("{value:<value_width$}"),
                Style::default().fg(Color::Rgb(230, 230, 240)),
            ),
        ]));
    }

    lines.push(Line::from(""));
    for (i, label) in ["Volver al menú", "Salir"].iter().enumerate() {
        let active = i == selected;
        let marker = if active { "▸ " } else { "  " };
        let style = if active {
            Style::default()
                .fg(Color::Rgb(245, 200, 80))
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Rgb(170, 170, 190))
        };
        lines.push(Line::from(Span::styled(format!("{marker}{label}"), style)));
    }

    // Centrado vertical dentro del marco, sin pasarse del alto disponible.
    let height = (lines.len() as u16).min(inner.height);
    let [_, middle, _] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(height),
        Constraint::Fill(1),
    ])
    .areas(inner);

    f.render_widget(Paragraph::new(lines).alignment(Alignment::Center), middle);
}

fn flavor(ending: Ending) -> &'static str {
    match ending {
        Ending::Victory => "El tesoro está a salvo y el reino ya sabe tu nombre.",
        Ending::Death => "El reino sigue igual. Otro aventurero ocupará tu sitio.",
    }
}

/// Filas del resumen. En victoria se añade el objetivo cumplido.
fn stat_lines(stats: &RunStats, ending: Ending) -> Vec<(&'static str, String)> {
    let mut lines = vec![
        ("Nombre", stats.name.clone()),
        ("Mundo", format!("#{:x}", stats.seed)),
        ("Tiempo", duration(stats.seconds)),
        ("Acciones", stats.turns.to_string()),
        (
            "Salas",
            format!("{} de {}", stats.rooms_visited, stats.rooms_total),
        ),
        ("Bajas", stats.kills.to_string()),
        (
            "Nivel",
            format!("{} · {}/{} XP", stats.level, stats.xp, stats.xp_to_next),
        ),
        ("Oro", stats.gold.to_string()),
    ];
    if ending == Ending::Victory {
        lines.push(("Botín", "el tesoro del reino".to_string()));
    }
    lines
}

fn duration(seconds: u64) -> String {
    format!("{}m {:02}s", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats() -> RunStats {
        RunStats {
            name: "Ana".to_string(),
            kingdom: "Brumaria".to_string(),
            seed: 42,
            seconds: 125,
            turns: 9,
            rooms_visited: 3,
            rooms_total: 12,
            kills: 2,
            level: 2,
            xp: 5,
            xp_to_next: 30,
            gold: 40,
        }
    }

    #[test]
    fn el_resumen_incluye_todas_las_estadisticas() {
        let lines = stat_lines(&stats(), Ending::Death);
        assert_eq!(lines.len(), 8);
        assert!(lines.iter().any(|(_, v)| v == "2m 05s"));
        assert!(lines.iter().any(|(_, v)| v == "3 de 12"));
        assert!(!lines.iter().any(|(label, _)| *label == "Botín"));
    }

    #[test]
    fn la_victoria_anade_el_botin() {
        let lines = stat_lines(&stats(), Ending::Victory);
        assert_eq!(lines.len(), 9);
        assert!(lines.iter().any(|(label, _)| *label == "Botín"));
    }
}
