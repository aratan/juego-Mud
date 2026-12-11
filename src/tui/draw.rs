//! Composición de la interfaz en paneles:
//!
//! ```text
//! ┌ Reino ──────────────────┬── Estado ──┐
//! │ clima, salas y encargos │ vida, oro… │
//! ├ Crónica ────────────────┼── Escena ──┤
//! │ (respuestas del juego)  ├── Mapa ────┤
//! │                         │ [?]─[@]    │
//! ├ entrada ────────────────┴────────────┤
//! ```

use std::collections::HashSet;
use std::time::Instant;

use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Color, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Paragraph},
    Frame,
};

use crate::engine::Game;
use crate::sprite;
use crate::ui::MsgKind;

use super::app::App;
use super::map;
use super::{card, panels, ranking, scene, status};

/// Anchura del panel derecho (estado + escena + mapa).
const RIGHT_WIDTH: u16 = 42;

/// Dibuja un fotograma completo de la interfaz.
pub fn draw(f: &mut Frame, app: &App, game: &Game) {
    // Un único bloqueo del mundo por fotograma: evita re-bloquear el
    // mutex dentro del mismo hilo.
    let world = game.world();

    // División general: área principal + línea de entrada.
    let [main_area, input_area] =
        Layout::vertical([Constraint::Min(3), Constraint::Length(4)]).areas(f.area());

    // Área principal: tarjeta + crónica a la izquierda, columna derecha.
    let [left_area, right_area] =
        Layout::horizontal([Constraint::Min(20), Constraint::Length(RIGHT_WIDTH)]).areas(main_area);

    // La tarjeta solo aparece si no deja la crónica sin sitio.
    let (card_area, log_area) = if left_area.height >= card::HEIGHT + 6 {
        let [card_area, log_area] =
            Layout::vertical([Constraint::Length(card::HEIGHT), Constraint::Min(3)])
                .areas(left_area);
        (Some(card_area), log_area)
    } else {
        (None, left_area)
    };

    // Con el portal conectado manda la foto de la otra simulación: su
    // mapa, sus salas y sus aventureros. Si no, el mundo local.
    let remote = game.remote_snapshot();
    let room_id = remote
        .map(|s| s.you.room.clone())
        .unwrap_or_else(|| game.player().room.clone());
    let me_name = remote
        .map(|s| s.you.name.clone())
        .unwrap_or_else(|| game.player().name.clone());
    let nodes: Vec<map::Node> = match remote {
        Some(snapshot) => snapshot
            .rooms
            .iter()
            .filter_map(|r| {
                Some(map::Node {
                    id: r.id.clone(),
                    x: r.x?,
                    y: r.y?,
                    exits: r.exits.clone(),
                })
            })
            .collect(),
        None => world
            .rooms()
            .into_iter()
            .filter_map(|(id, r)| {
                let (x, y) = r.pos?;
                Some(map::Node {
                    id,
                    x,
                    y,
                    exits: r.exits_list().iter().map(|d| d.to_string()).collect(),
                })
            })
            .collect(),
    };
    let visited: HashSet<String> = match remote {
        // Del reino remoto se conoce el mapa entero; se dibuja todo.
        Some(_) => nodes.iter().map(|n| n.id.clone()).collect(),
        None => app.visited.clone(),
    };
    let others: Vec<(String, String)> = remote
        .map(|s| {
            s.players
                .iter()
                .map(|p| (p.room.clone(), p.name.clone()))
                .collect()
        })
        .unwrap_or_default();
    // Leyenda del mapa: nombre completo y sala de cada aventurero, para
    // que la inicial del nodo no sea un jeroglífico.
    let legend_entries: Vec<String> = others
        .iter()
        .map(|(room, name)| {
            let place = match remote {
                Some(snapshot) => snapshot
                    .rooms
                    .iter()
                    .find(|r| &r.id == room)
                    .map(|r| r.name.clone()),
                None => world.room(room).map(|r| r.name.clone()),
            }
            .unwrap_or_else(|| room.clone());
            format!("{name} ({place})")
        })
        .collect();
    let legend = map::legend(&legend_entries, RIGHT_WIDTH.saturating_sub(2) as usize, 2);

    // El mapa crece con el reino y su leyenda, pero nunca se come el panel
    // de estado.
    let map_h = (map::panel_height(&nodes) + legend.len() as u16)
        .min(right_area.height.saturating_sub(4))
        .max(5);

    // Escena de la sala: sprite + nombre. Solo aparece si sobra altura
    // para el estado y el mapa; si no, se omite sin romper el diseño.
    let scene = remote
        .is_none()
        .then(|| sprite::scene_for(app.sprites, &world, &room_id));
    let scene_h = scene.as_ref().map(|s| s.sprite.rows() + 2).unwrap_or(0);
    let show_scene = scene.is_some() && right_area.height >= map_h + scene_h + 7;

    let constraints = if show_scene {
        vec![
            Constraint::Fill(1),
            Constraint::Length(scene_h),
            Constraint::Length(map_h),
        ]
    } else {
        vec![Constraint::Fill(1), Constraint::Length(map_h)]
    };
    let areas = Layout::vertical(constraints).split(right_area);

    if remote.is_none() {
        if let Some(area) = card_area {
            card::render(f, game, &world, area);
        }
    }
    render_log(f, app, log_area);
    match remote {
        Some(snapshot) => status::render_remote(f, snapshot, areas[0]),
        None => status::render(f, game, &world, areas[0]),
    }
    if show_scene {
        if let Some(scene) = &scene {
            scene::render(f, scene, areas[1]);
        }
    }
    panels::render_map(
        f,
        &nodes,
        &visited,
        &room_id,
        &others,
        &legend,
        areas[areas.len() - 1],
    );
    panels::render_input(f, app, game, input_area);

    // El ranking se pinta encima de todo y se va solo a los dos segundos.
    if remote.is_none() && ranking::visible(app.ranking_until, Instant::now()) {
        let full = f.area();
        ranking::render(f, &world, &me_name, full);
    }

    // El selector del portal se dibuja encima de todo lo demás.
    super::portal::render(f, app);
}

/// Estilo según el tipo de mensaje.
fn kind_style(kind: MsgKind) -> Style {
    match kind {
        MsgKind::Text => Style::new(),
        MsgKind::Notice => Style::new().fg(Color::Yellow),
        MsgKind::Error => Style::new().fg(Color::Red),
        MsgKind::Success => Style::new().fg(Color::Green),
        MsgKind::Highlight => Style::new().bold(),
        MsgKind::Dim => Style::new().fg(Color::DarkGray),
        MsgKind::Room => Style::new().fg(Color::Cyan).bold(),
        MsgKind::Threat => Style::new().fg(Color::Red).bold(),
    }
}

/// Panel de la crónica: respuestas del juego, desplazable.
fn render_log(f: &mut Frame, app: &App, area: Rect) {
    // Las líneas largas se recortan con «…» para no cortar a media palabra
    // ni romper el cálculo del desplazamiento.
    let block = Block::bordered().title(" Crónica ");
    let inner = block.inner(area);
    let lines: Vec<Line> = app
        .log
        .iter()
        .map(|e| {
            let text = truncate(&e.text, inner.width as usize);
            Line::from(Span::styled(text, kind_style(e.kind)))
        })
        .collect();

    // Ventana visible: al final salvo que el jugador haya subido.
    let offset = lines
        .len()
        .saturating_sub(inner.height as usize + app.scroll);

    let paragraph = Paragraph::new(lines)
        .block(block)
        .scroll((offset as u16, 0));
    f.render_widget(paragraph, area);
}

/// Recorta `text` a `width` caracteres, añadiendo «…» si sobra texto.
pub(super) fn truncate(text: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    if text.chars().count() <= width {
        return text.to_string();
    }
    let mut out: String = text.chars().take(width - 1).collect();
    out.push('…');
    out
}
