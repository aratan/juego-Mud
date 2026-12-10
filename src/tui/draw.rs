//! Composición de la interfaz en paneles:
//!
//! ```text
//! ┌ Crónica ────────────────┬── Estado ──┐
//! │ (respuestas del juego)  │ vida, oro… │
//! │                         ├── Mapa ────┤
//! │                         │ [?]─[@]    │
//! ├ entrada ────────────────┴────────────┤
//! ```

use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Color, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Paragraph},
    Frame,
};

use crate::engine::Game;
use crate::ui::MsgKind;
use crate::world::World;

use super::app::App;
use super::map::{self, MapWidget};

/// Anchura del panel derecho (estado + mapa).
const RIGHT_WIDTH: u16 = 42;

/// Dibuja un fotograma completo de la interfaz.
pub fn draw(f: &mut Frame, app: &App, game: &Game) {
    // Un único bloqueo del mundo por fotograma: evita re-bloquear el
    // mutex dentro del mismo hilo.
    let world = game.world();

    // División general: área principal + línea de entrada.
    let [main_area, input_area] =
        Layout::vertical([Constraint::Min(3), Constraint::Length(4)]).areas(f.area());

    // Área principal: crónica a la izquierda, columna derecha.
    let [log_area, right_area] =
        Layout::horizontal([Constraint::Min(20), Constraint::Length(RIGHT_WIDTH)]).areas(main_area);

    // El mapa crece con el reino, pero nunca se come el panel de estado.
    let map_h = map::panel_height(&world)
        .min(right_area.height.saturating_sub(4))
        .max(5);
    let [status_area, map_area] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(map_h)]).areas(right_area);

    render_log(f, app, log_area);
    render_status(f, game, &world, status_area);
    render_map(f, &world, app, &game.player().room, map_area);
    render_input(f, app, game, input_area);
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
fn truncate(text: &str, width: usize) -> String {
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

/// Panel de estado: vida, oro, sala actual, mobs e inventario.
fn render_status(f: &mut Frame, game: &Game, world: &World, area: Rect) {
    let player = game.player();
    let dim = Style::new().fg(Color::DarkGray);

    let mut lines = vec![Line::from(Span::styled(
        player.name.clone(),
        Style::new().bold(),
    ))];

    // Barra de vida con color según el porcentaje.
    let ratio = if player.max_hp > 0 {
        player.hp as f64 / player.max_hp as f64
    } else {
        0.0
    };
    // Barra adaptada al ancho del panel para que no se parta en dos líneas.
    let bar_width = area.width.saturating_sub(14).min(18) as usize;
    let filled = (ratio * bar_width as f64).round() as usize;
    let bar_color = if ratio > 0.5 {
        Color::Green
    } else if ratio > 0.25 {
        Color::Yellow
    } else {
        Color::Red
    };
    lines.push(Line::from(vec![
        Span::styled("Vida ", dim),
        Span::styled("█".repeat(filled), Style::new().fg(bar_color).bold()),
        Span::styled(format!("░{}", player.hp), Style::new().fg(Color::DarkGray)),
        Span::styled(format!("/{}", player.max_hp), dim),
    ]));

    lines.push(Line::from(Span::styled(
        format!("Oro: {} · Bajas: {}", player.carried_value(), player.kills),
        dim,
    )));
    lines.push(Line::from(Span::styled(
        format!("Fuerza: {}", player.strength),
        dim,
    )));
    lines.push(Line::from(""));

    // Sala actual, salidas y mobs presentes.
    let room_id = player.room.clone();
    if let Some(room) = world.room(&room_id) {
        lines.push(Line::from(Span::styled(
            room.name.clone(),
            Style::new().fg(Color::Cyan).bold(),
        )));
        let exits: Vec<String> = room.exits_list().iter().map(|d| d.to_string()).collect();
        lines.push(Line::from(Span::styled(
            format!("Salidas: {}", exits.join(", ")),
            dim,
        )));

        for mob in world.mobs_in(&room_id) {
            if mob.hostile {
                lines.push(Line::from(Span::styled(
                    format!("⚔ {} ({} HP, {} STR)", mob.name, mob.hp, mob.strength),
                    Style::new().fg(Color::Red).bold(),
                )));
            } else {
                lines.push(Line::from(Span::styled(
                    format!("◈ {} ({} HP)", mob.name, mob.hp),
                    Style::new().fg(Color::Blue),
                )));
            }
        }

        if !room.items.is_empty() {
            let items: Vec<String> = room.items.iter().map(|i| i.name.clone()).collect();
            lines.push(Line::from(Span::styled(
                format!("Suelo: {}", items.join(", ")),
                dim,
            )));
        }
    }

    lines.push(Line::from(""));

    // Inventario.
    lines.push(Line::from(Span::styled("Inventario:", Style::new().bold())));
    if player.inventory.is_empty() {
        lines.push(Line::from(Span::styled("  (vacío)", dim)));
    } else {
        for item in &player.inventory {
            lines.push(Line::from(Span::styled(
                format!("  · {}", item.name),
                Style::new().fg(Color::White),
            )));
        }
    }

    let paragraph = Paragraph::new(lines)
        .block(Block::bordered().title(" Estado "))
        .wrap(ratatui::widgets::Wrap { trim: true });
    f.render_widget(paragraph, area);
}

/// Panel del mapa del mundo.
fn render_map(f: &mut Frame, world: &World, app: &App, current: &str, area: Rect) {
    let widget = MapWidget {
        world,
        current,
        visited: &app.visited,
    };
    let block = Block::bordered().title(" Mapa ");
    // El widget se limita al interior: si no, sus corredores tapan el borde.
    let inner = block.inner(area);
    f.render_widget(block, area);
    f.render_widget(widget, inner);
}

/// Línea de entrada del jugador con su pista de teclas.
fn render_input(f: &mut Frame, app: &App, game: &Game, area: Rect) {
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
