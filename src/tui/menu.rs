//! Menú de arranque: partida nueva, continuar la guardada, escribir una
//! semilla concreta o consultar los récords de partidas anteriores.

use std::io::{self, IsTerminal};
use std::time::Duration;

use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
    Terminal,
};

use crate::save;

use super::seed::parse_seed;

/// Decisión tomada en el menú.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    /// Partida nueva; `Some(semilla)` repite un mundo concreto.
    New(Option<u64>),
    /// Continuar la partida guardada.
    Continue,
}

/// Opciones de un menú con o sin partida guardada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Choice {
    New,
    Continue,
    Seed,
    Quit,
}

impl Choice {
    fn label(self) -> &'static str {
        match self {
            Choice::New => "Nueva partida",
            Choice::Continue => "Continuar partida",
            Choice::Seed => "Elegir semilla",
            Choice::Quit => "Salir",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Choose,
    Seed,
}

/// Muestra el menú. Devuelve `None` si el jugador quiere salir.
pub fn run() -> io::Result<Option<Start>> {
    // Sin terminal interactiva no hay menú: se continúa o se empieza.
    if !io::stdout().is_terminal() {
        return Ok(Some(if save::exists() {
            Start::Continue
        } else {
            Start::New(None)
        }));
    }

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout))?;

    let result = run_menu(&mut terminal);

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    result
}

fn run_menu(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> io::Result<Option<Start>> {
    let saved = save::read().ok();
    let records = save::records::load();
    let mut step = Step::Choose;
    let mut selected = 0usize;
    let mut seed_input = String::new();
    let mut error: Option<String> = None;

    loop {
        let mut choices = vec![Choice::New];
        if saved.is_some() {
            choices.push(Choice::Continue);
        }
        choices.push(Choice::Seed);
        choices.push(Choice::Quit);
        selected = selected.min(choices.len() - 1);

        terminal.draw(|f| {
            draw(
                f,
                &View {
                    choices: &choices,
                    selected,
                    step,
                    seed_input: &seed_input,
                    error: error.as_deref(),
                    saved: saved.as_ref(),
                    records: &records,
                },
            )
        })?;

        if !event::poll(Duration::from_millis(120))? {
            continue;
        }
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }

        match step {
            Step::Choose => match key.code {
                KeyCode::Up | KeyCode::Char('k') => {
                    selected = (selected + choices.len() - 1) % choices.len();
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    selected = (selected + 1) % choices.len();
                }
                KeyCode::Esc | KeyCode::Char('q') => return Ok(None),
                KeyCode::Enter => match choices[selected] {
                    Choice::New => return Ok(Some(Start::New(None))),
                    Choice::Continue => return Ok(Some(Start::Continue)),
                    Choice::Seed => {
                        step = Step::Seed;
                        error = None;
                    }
                    Choice::Quit => return Ok(None),
                },
                _ => {}
            },
            Step::Seed => match key.code {
                KeyCode::Esc => {
                    step = Step::Choose;
                    seed_input.clear();
                    error = None;
                }
                KeyCode::Enter => match parse_seed(&seed_input) {
                    Some(seed) => return Ok(Some(Start::New(Some(seed)))),
                    None => {
                        error = Some("Semilla no válida: hexadecimal (a1b2) o decimal.".to_string())
                    }
                },
                KeyCode::Backspace => {
                    seed_input.pop();
                }
                KeyCode::Char(c) if seed_input.len() < 20 => seed_input.push(c),
                _ => {}
            },
        }
    }
}

/// Todo lo que se pinta en un fotograma del menú.
struct View<'a> {
    choices: &'a [Choice],
    selected: usize,
    step: Step,
    seed_input: &'a str,
    error: Option<&'a str>,
    saved: Option<&'a save::SaveGame>,
    records: &'a save::records::Records,
}

fn draw(f: &mut ratatui::Frame, view: &View<'_>) {
    let area = f.area();
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::Rgb(75, 75, 95)))
        .title(Span::styled(
            " ◈ CRÓNICAS DE SOMBRIA ",
            Style::default()
                .fg(Color::Rgb(180, 140, 255))
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let dim = Style::default().fg(Color::Rgb(120, 120, 150));
    let mut lines = vec![
        Line::from(Span::styled(
            "Un reino abierto, una aventura y mil formas de perderse.",
            dim,
        )),
        Line::from(""),
    ];

    match view.step {
        Step::Choose => {
            for (i, choice) in view.choices.iter().enumerate() {
                let active = i == view.selected;
                let marker = if active { "▸ " } else { "  " };
                let style = if active {
                    Style::default()
                        .fg(Color::Rgb(245, 200, 80))
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::Rgb(170, 170, 190))
                };
                lines.push(Line::from(Span::styled(
                    format!("{marker}{}", choice.label()),
                    style,
                )));
            }
            if let Some(save) = view.saved {
                lines.push(Line::from(""));
                lines.push(Line::from(Span::styled(
                    format!("Guardado: {}", save::summary(save)),
                    Style::default().fg(Color::DarkGray),
                )));
            }
            if !view.records.is_empty() {
                lines.push(Line::from(""));
                lines.push(Line::from(Span::styled(
                    "Récords",
                    Style::default()
                        .fg(Color::Rgb(180, 140, 255))
                        .add_modifier(Modifier::BOLD),
                )));
                if let Some(last) = view.records.last_line() {
                    lines.push(Line::from(Span::styled(
                        last,
                        Style::default().fg(Color::Rgb(200, 200, 220)),
                    )));
                }
                for world in view.records.worlds.iter().take(3) {
                    lines.push(Line::from(Span::styled(
                        format!("  {}", save::records::Records::world_line(world)),
                        Style::default().fg(Color::DarkGray),
                    )));
                }
                lines.push(Line::from(Span::styled(
                    view.records.tally(),
                    Style::default().fg(Color::DarkGray),
                )));
            }
        }
        Step::Seed => {
            lines.push(Line::from(Span::styled(
                "Semilla del mundo (hexadecimal o decimal):",
                Style::default().fg(Color::Rgb(170, 170, 190)),
            )));
            lines.push(Line::from(vec![
                Span::styled(
                    " » ",
                    Style::default()
                        .fg(Color::Rgb(245, 200, 80))
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(view.seed_input.to_string()),
                Span::styled(" ", Style::default().bg(Color::Gray)),
            ]));
            lines.push(Line::from(Span::styled(
                "La misma semilla genera el mismo reino. Intro para empezar.",
                Style::default().fg(Color::DarkGray),
            )));
        }
    }

    if let Some(error) = view.error {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            error.to_string(),
            Style::default().fg(Color::Red),
        )));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "↑/↓ mover · Intro elegir · Esc salir",
        Style::default().fg(Color::Rgb(110, 110, 130)),
    )));

    f.render_widget(Paragraph::new(lines), inner);
}
