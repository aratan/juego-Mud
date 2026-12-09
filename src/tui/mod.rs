//! Interfaz TUI: terminal, bucle de eventos y fotogramas.
//!
//! La TUI no contiene lógica de juego: solo captura teclado, drena los
//! mensajes de `ui`, delega los comandos en `engine::Game` y redibuja.

pub mod app;
mod draw;
mod map;
pub mod splash;

use std::io::{self, Stdout};
use std::time::Duration;

use crossterm::{
    event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};

use crate::engine::Game;

use app::App;

/// Intervalo de redibujado cuando no llegan eventos.
const TICK: Duration = Duration::from_millis(100);

/// Ejecuta la partida con interfaz TUI hasta que el jugador termina.
pub fn run(game: &mut Game) -> io::Result<()> {
    let terminal = setup_terminal()?;
    let _guard = TerminalGuard;
    let result = game_loop(terminal, game);
    drop(_guard);
    result
}

/// Garantiza restaurar la terminal aunque el bucle entre en pánico.
struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
    }
}

fn setup_terminal() -> io::Result<Terminal<CrosstermBackend<Stdout>>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    Terminal::new(CrosstermBackend::new(stdout))
}

/// Bucle principal: drenar mensajes → dibujar → procesar teclado.
fn game_loop(mut terminal: Terminal<CrosstermBackend<Stdout>>, game: &mut Game) -> io::Result<()> {
    game.intro();
    let mut app = App::new(game);

    loop {
        app.drain(game);
        terminal.draw(|f| draw::draw(f, &app, game))?;

        if event::poll(TICK)? {
            if let Event::Key(key) = event::read()? {
                // En Windows se repiten eventos de tecla; solo nos
                // interesan las pulsaciones reales.
                if key.kind == KeyEventKind::Press && handle_key(key, &mut app, game) {
                    return Ok(());
                }
            }
        }
    }
}

/// Procesa una pulsación. Devuelve `true` si hay que cerrar la TUI.
fn handle_key(key: KeyEvent, app: &mut App, game: &mut Game) -> bool {
    // Ctrl+C sale siempre, incluso con la partida en curso.
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
        return true;
    }

    // Fin de partida: Intro o Esc la cierran.
    if game.finished() {
        return matches!(key.code, KeyCode::Enter | KeyCode::Esc);
    }

    match key.code {
        KeyCode::Char(c) => app.input.push(c),
        KeyCode::Backspace => {
            app.input.pop();
        }
        KeyCode::Delete => app.input.clear(),
        KeyCode::Esc => app.input.clear(),
        KeyCode::Enter => {
            if let Some((verb, args)) = app.submit() {
                game.dispatch(&verb, args);
            }
        }
        KeyCode::Up => app.scroll_up(1),
        KeyCode::Down => app.scroll_down(1),
        KeyCode::PageUp => app.scroll_up(10),
        KeyCode::PageDown => app.scroll_down(10),
        KeyCode::Home => app.scroll = usize::MAX,
        KeyCode::End => app.scroll = 0,
        _ => {}
    }
    false
}
