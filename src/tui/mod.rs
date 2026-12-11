//! Interfaz TUI: terminal, bucle de eventos y fotogramas.
//!
//! La TUI no contiene lógica de juego: solo captura teclado, drena los
//! mensajes de `ui`, delega los comandos en `engine::Game` y redibuja.

pub mod app;
mod card;
mod draw;
pub mod epilogue;
mod map;
pub mod menu;
mod panels;
mod portal;
mod ranking;
mod scene;
mod seed;
pub mod splash;
mod status;

use std::io::{self, Stdout};
use std::time::{Duration, Instant};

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
        // Chat y avisos de otros aventureros conectados al mismo reino.
        game.poll_social();
        app.drain(game);
        // Al pisar el portal se ofrece la lista de simulaciones descubiertas.
        if game.take_portal_offer() {
            app.open_portal(game);
        }
        terminal.draw(|f| draw::draw(f, &app, game))?;

        // La partida terminó (muerte, victoria o salida): el epílogo y el
        // menú los lleva `main`, fuera de la TUI.
        if game.finished() {
            return Ok(());
        }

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

/// Acción elegida en el selector del portal.
enum Action {
    Connect(crate::net::discovery::Peer, String),
    Refresh,
    Close,
}

/// Procesa una pulsación. Devuelve `true` si hay que cerrar la TUI.
fn handle_key(key: KeyEvent, app: &mut App, game: &mut Game) -> bool {
    // Ctrl+C sale siempre, incluso con la partida en curso.
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
        return true;
    }

    // El selector del portal captura el teclado mientras esté abierto.
    if app.portal.is_some() {
        let action = {
            let menu = app.portal.as_mut().expect("selector abierto");
            if menu.token.is_some() {
                match key.code {
                    KeyCode::Enter => menu
                        .selected_peer()
                        .map(|peer| Action::Connect(peer, menu.token.clone().unwrap_or_default())),
                    KeyCode::Backspace => {
                        menu.pop_token();
                        None
                    }
                    KeyCode::Esc => {
                        menu.cancel_token();
                        None
                    }
                    KeyCode::Char(c) => {
                        menu.push_token(c);
                        None
                    }
                    _ => None,
                }
            } else {
                match key.code {
                    KeyCode::Up => {
                        menu.up();
                        None
                    }
                    KeyCode::Down => {
                        menu.down();
                        None
                    }
                    KeyCode::Enter => match menu.selected_peer() {
                        Some(peer) if peer.locked => {
                            // Cada sala puede tener un token distinto: se pide
                            // siempre, proponiendo el del entorno si lo hay.
                            menu.ask_token();
                            if let Ok(known) = std::env::var("MUD_ROOM_TOKEN") {
                                if !known.is_empty() {
                                    menu.token = Some(known);
                                }
                            }
                            None
                        }
                        Some(peer) => Some(Action::Connect(peer, String::new())),
                        None => None,
                    },
                    KeyCode::F(4) => {
                        menu.toggle_metrics();
                        if menu.show_metrics {
                            menu.metrics = std::env::var("MUD_MATCHMAKER")
                                .ok()
                                .filter(|server| !server.trim().is_empty())
                                .and_then(|server| crate::net::matchmaking::metrics(&server).ok());
                        }
                        None
                    }
                    KeyCode::F(5) => Some(Action::Refresh),
                    KeyCode::Backspace => {
                        menu.pop_filter();
                        None
                    }
                    KeyCode::Esc => {
                        if menu.filter.is_empty() {
                            Some(Action::Close)
                        } else {
                            menu.clear_filter();
                            None
                        }
                    }
                    KeyCode::Char(c) => {
                        menu.push_filter(c);
                        None
                    }
                    _ => None,
                }
            }
        };
        match action {
            Some(Action::Connect(peer, token)) => {
                app.portal = None;
                if !token.is_empty() {
                    // El cliente del relay lee el token de la sala del entorno.
                    std::env::set_var("MUD_ROOM_TOKEN", token);
                }
                game.connect_peer(peer);
            }
            Some(Action::Refresh) => {
                let peers = game.portal_choices();
                if let Some(menu) = app.portal.as_mut() {
                    menu.refresh(peers);
                }
            }
            Some(Action::Close) | None => {
                if matches!(action, Some(Action::Close)) {
                    app.portal = None;
                }
            }
        }
        return false;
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
                // El ranking no es una acción: se muestra en una ventana
                // flotante que se cierra sola y no gasta turno.
                if ranking::is_ranking(&verb) {
                    app.show_ranking_at(Instant::now());
                } else {
                    game.dispatch(&verb, args);
                }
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
