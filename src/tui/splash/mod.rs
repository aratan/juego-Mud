//! Pantalla de arranque: arte animado, brasas y banda sonora.

mod art;
mod audio;
mod embers;

use std::io::{self, IsTerminal};
use std::time::{Duration, Instant};

use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Gauge, Paragraph},
    Terminal,
};

use crate::util::Rng;

use art::{LORE_STEPS, MODERN_BANNER};
use embers::{frange, Ember};

pub use audio::AudioPlayer;

/// Elige el cartel según el espacio: arte completo con el d20, solo el
/// título en bloques (3 líneas) o una única línea de texto en
/// terminales muy estrechas.
fn banner_for(width: u16, height: u16) -> &'static [&'static str] {
    if width >= 78 && height >= 32 {
        MODERN_BANNER
    } else if width >= 76 {
        &MODERN_BANNER[MODERN_BANNER.len() - 3..]
    } else {
        &["C R Ó N I C A S   D E   S O M B R I A"]
    }
}

/// Arranca la banda sonora. Se llama desde `main` antes del splash para
/// que la música suene también durante la partida, aunque el splash se
/// omita (sin TTY o con `MUD_SPLASH_SECS=0`). Hay que conservar el
/// reproductor devuelto hasta el final.
pub fn play_music() -> Option<AudioPlayer> {
    audio::start_soundtrack()
}

/// Muestra el splash animado. Sin terminal interactiva (o con
/// `MUD_SPLASH_SECS=0`) no hace nada.
pub fn run() -> io::Result<()> {
    let seconds = std::env::var("MUD_SPLASH_SECS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(7);
    if seconds == 0 || !io::stdout().is_terminal() {
        return Ok(());
    }

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let splash_res = run_modern_splash(&mut terminal, Duration::from_secs(seconds));

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    splash_res?;
    Ok(())
}

fn run_modern_splash(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    duration: Duration,
) -> io::Result<bool> {
    let start = Instant::now();
    let size = terminal.size()?;

    let mut rng = Rng::new();
    let mut embers: Vec<Ember> = (0..65)
        .map(|_| {
            let mut e = Ember::spawn(&mut rng, size.width, size.height);
            e.set_y(frange(&mut rng, 2.0, size.height.max(3) as f32));
            e
        })
        .collect();

    loop {
        let elapsed = start.elapsed();
        if elapsed >= duration {
            return Ok(true);
        }

        let progress = (elapsed.as_secs_f64() / duration.as_secs_f64()).clamp(0.0, 1.0);
        let term_size = terminal.size()?;
        // El cartel se adapta también si redimensionan durante el splash.
        let banner = banner_for(term_size.width, term_size.height);
        // En el arte completo las 15 primeras líneas son el d20; en el
        // compacto todo son letras del título.
        let d20_lines = if std::ptr::eq(banner, MODERN_BANNER) {
            15
        } else {
            0
        };

        for ember in &mut embers {
            ember.update(&mut rng, term_size.width, term_size.height);
        }

        // Efecto de revelado progresivo (scanline) en los primeros 1.4 segundos
        let reveal_ratio = (elapsed.as_secs_f64() / 1.4).clamp(0.0, 1.0);
        let visible_lines = (banner.len() as f64 * reveal_ratio).ceil() as usize;

        let step_idx = ((progress * LORE_STEPS.len() as f64) as usize).min(LORE_STEPS.len() - 1);
        let status_text = LORE_STEPS[step_idx];

        terminal.draw(|frame| {
            let area = frame.area();

            // Marco minimalista con esquinas redondeadas y tono acero oscuro
            let outer_block = Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(Color::Rgb(75, 75, 95)))
                .title(Span::styled(
                    " ◈ AETHER-MUD ENGINE // v2.6 ",
                    Style::default()
                        .fg(Color::Rgb(180, 140, 255))
                        .add_modifier(Modifier::BOLD),
                ))
                .title_alignment(Alignment::Right);

            let inner = outer_block.inner(area);
            frame.render_widget(outer_block, area);

            // Layout principal (se calcula antes de las brasas para no
            // pintarlas encima de la barra de progreso ni del pie).
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Min(1),
                    Constraint::Length(banner.len() as u16),
                    Constraint::Length(2),
                    Constraint::Length(3),
                    Constraint::Length(2),
                    Constraint::Min(1),
                ])
                .split(inner);

            // 1. Capa de fondo: brasas ascendentes solo en los huecos
            // libres, nunca sobre los paneles.
            let covers = |r: Rect, x: u16, y: u16| {
                x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height
            };
            for ember in &embers {
                let ex = ember.x() as u16;
                let ey = ember.y() as u16;
                let px = inner.x + ex;
                let py = inner.y + ey;
                let over_panel = chunks[1..=4].iter().any(|r| covers(*r, px, py));
                if ex < inner.width && ey < inner.height && !over_panel {
                    let (ch, col) = ember.render_info();
                    let rect = Rect::new(px, py, 1, 1);
                    frame.render_widget(
                        Paragraph::new(ch.to_string()).style(Style::default().fg(col)),
                        rect,
                    );
                }
            }

            // 2. Banner con degradado TrueColor y línea de forja
            let mut styled_lines = Vec::with_capacity(banner.len());
            for (i, &line_str) in banner.iter().enumerate() {
                if i > visible_lines {
                    styled_lines.push(Line::from(""));
                    continue;
                }

                // La línea que se está «forjando» brilla en blanco puro
                let color = if i == visible_lines && reveal_ratio < 1.0 {
                    Color::Rgb(255, 255, 255)
                } else if i < d20_lines {
                    // Degradado para el d20 (violeta arcano → azul hielo)
                    let t = i as f32 / d20_lines.max(1) as f32;
                    Color::Rgb(
                        (180.0 * (1.0 - t) + 70.0 * t) as u8,
                        (110.0 * (1.0 - t) + 210.0 * t) as u8,
                        255,
                    )
                } else {
                    // Degradado para el título (oro viejo → carmesí)
                    let t = i.saturating_sub(d20_lines) as f32 / 4.0;
                    Color::Rgb(
                        245,
                        (200.0 * (1.0 - t) + 65.0 * t) as u8,
                        (80.0 * (1.0 - t) + 75.0 * t) as u8,
                    )
                };

                styled_lines.push(Line::from(Span::styled(
                    line_str,
                    Style::default().fg(color).add_modifier(Modifier::BOLD),
                )));
            }

            let banner_widget = Paragraph::new(styled_lines).alignment(Alignment::Center);
            frame.render_widget(banner_widget, chunks[1]);

            // 3. Barra de progreso minimalista
            let gauge_layout = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([
                    Constraint::Percentage(22),
                    Constraint::Percentage(56),
                    Constraint::Percentage(22),
                ])
                .split(chunks[3]);

            let mut gauge_block = Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Plain)
                .border_style(Style::default().fg(Color::Rgb(90, 90, 110)));
            // El rótulo largo solo cabe en barras anchas.
            if gauge_layout[1].width >= 38 {
                gauge_block = gauge_block.title(Span::styled(
                    format!(" {} ", status_text),
                    Style::default().fg(Color::Rgb(200, 200, 220)),
                ));
            }

            let gauge = Gauge::default()
                .block(gauge_block)
                .gauge_style(
                    Style::default()
                        .fg(Color::Rgb(220, 50, 75))
                        .bg(Color::Rgb(25, 25, 35)),
                )
                .ratio(progress);

            frame.render_widget(gauge, gauge_layout[1]);

            // 4. Pie con pulso suave en el botón de acción
            let alpha = ((elapsed.as_secs_f32() * 5.0).sin() * 0.5 + 0.5) * 155.0 + 100.0;
            let key_color = Color::Rgb(alpha as u8, alpha as u8, 255);

            let footer = Paragraph::new(Line::from(vec![
                Span::styled("PRESS ", Style::default().fg(Color::Rgb(110, 110, 130))),
                Span::styled(
                    "[ ENTER ]",
                    Style::default().fg(key_color).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    " TO ENTER THE REALM",
                    Style::default().fg(Color::Rgb(110, 110, 130)),
                ),
            ]))
            .alignment(Alignment::Center);

            frame.render_widget(footer, chunks[4]);
        })?;

        if event::poll(Duration::from_millis(16))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    match key.code {
                        KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Esc => {
                            return Ok(false);
                        }
                        _ => {}
                    }
                }
            }
        }
    }
}
