//! Panel de estado: vida, oro, sala actual, mobs e inventario.

use ratatui::{
    layout::Rect,
    style::{Color, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Paragraph},
    Frame,
};

use crate::engine::Game;
use crate::world::World;

pub(super) fn render(f: &mut Frame, game: &Game, world: &World, area: Rect) {
    let player = game.player();
    let dim = Style::new().fg(Color::DarkGray);

    let mut lines = vec![Line::from(Span::styled(
        player.name.clone(),
        Style::new().bold(),
    ))];

    // Barra de vida con color según el porcentaje.
    let ratio = if player.max_hp() > 0 {
        player.hp() as f64 / player.max_hp() as f64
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
        Span::styled(
            format!("░{}", player.hp()),
            Style::new().fg(Color::DarkGray),
        ),
        Span::styled(format!("/{}", player.max_hp()), dim),
    ]));

    lines.push(Line::from(Span::styled(
        format!("Oro: {} · Bajas: {}", player.gold(), player.kills),
        dim,
    )));
    if let Some(text) = truce(world, &player.name) {
        lines.push(Line::from(Span::styled(
            text,
            Style::new().fg(Color::Green).bold(),
        )));
    }
    if game.online() {
        lines.push(Line::from(Span::styled(
            "Reino compartido: conectado",
            Style::new().fg(Color::Green),
        )));
    }
    lines.push(Line::from(Span::styled(
        format!(
            "{} · Fuerza {}",
            player.progression.label(),
            player.strength()
        ),
        Style::new().fg(Color::Magenta),
    )));
    if let Some(goal) = player.quests.main_objective() {
        lines.push(Line::from(Span::styled(
            format!("Objetivo: {goal}"),
            Style::new().fg(Color::Yellow),
        )));
    }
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

        // Otros aventureros conectados en la misma sala.
        for other in world.social.in_room(&room_id, &player.name) {
            lines.push(Line::from(Span::styled(
                format!(
                    "◉ {} (nivel {} · {}/{} PS)",
                    other.name,
                    other.level,
                    other.effective_hp(),
                    other.max_hp
                ),
                Style::new().fg(Color::LightGreen),
            )));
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

/// Estado del aventurero tal y como lo ve la simulación conectada.
pub(super) fn render_remote(f: &mut Frame, snapshot: &crate::net::snapshot::Snapshot, area: Rect) {
    let you = &snapshot.you;
    let dim = Style::new().fg(Color::DarkGray);
    let mut lines = vec![Line::from(Span::styled(
        you.name.clone(),
        Style::new().bold(),
    ))];

    let ratio = if you.max_hp > 0 {
        you.hp as f64 / you.max_hp as f64
    } else {
        0.0
    };
    let bar_width = area.width.saturating_sub(14).min(18) as usize;
    let filled = (ratio.clamp(0.0, 1.0) * bar_width as f64).round() as usize;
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
        Span::styled(format!("░{}", you.hp), Style::new().fg(Color::DarkGray)),
        Span::styled(format!("/{}", you.max_hp), dim),
    ]));
    lines.push(Line::from(Span::styled(
        format!("Oro: {} · Bajas: {}", you.gold, you.kills),
        dim,
    )));
    lines.push(Line::from(Span::styled(
        "Reino compartido: conectado",
        Style::new().fg(Color::Green),
    )));
    lines.push(Line::from(Span::styled(
        format!("Nivel {} · XP {}/{}", you.level, you.xp, you.xp_to_next),
        Style::new().fg(Color::Magenta),
    )));
    lines.push(Line::from(""));

    if let Some(room) = snapshot.rooms.iter().find(|r| r.id == you.room) {
        lines.push(Line::from(Span::styled(
            room.name.clone(),
            Style::new().fg(Color::Cyan).bold(),
        )));
        lines.push(Line::from(Span::styled(
            format!("Salidas: {}", room.exits.join(", ")),
            dim,
        )));
        for mob in &room.mobs {
            let (text, style) = if mob.hostile {
                (
                    format!("⚔ {} ({} HP)", mob.name, mob.hp),
                    Style::new().fg(Color::Red).bold(),
                )
            } else {
                (
                    format!("◈ {} ({} HP)", mob.name, mob.hp),
                    Style::new().fg(Color::Blue),
                )
            };
            lines.push(Line::from(Span::styled(text, style)));
        }
        for other in snapshot.players.iter().filter(|p| p.room == you.room) {
            lines.push(Line::from(Span::styled(
                format!(
                    "◉ {} (nivel {} · {}/{} PS)",
                    other.name, other.level, other.hp, other.max_hp
                ),
                Style::new().fg(Color::LightGreen),
            )));
        }
        if !room.items.is_empty() {
            lines.push(Line::from(Span::styled(
                format!("Suelo: {}", room.items.join(", ")),
                dim,
            )));
        }
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled("Inventario:", Style::new().bold())));
    if you.inventory.is_empty() {
        lines.push(Line::from(Span::styled("  (vacío)", dim)));
    } else {
        for item in &you.inventory {
            lines.push(Line::from(Span::styled(
                format!("  · {item}"),
                Style::new().fg(Color::White),
            )));
        }
    }

    let paragraph = Paragraph::new(lines).block(Block::bordered().title(" Estado · reino "));
    f.render_widget(paragraph, area);
}

/// Aviso de tregua activa: con quién no puedes pelear (y que no puede
/// contigo) hasta moverte de sala o atacar.
fn truce(world: &World, name: &str) -> Option<String> {
    let foe = world
        .social
        .presence(name)
        .and_then(|p| p.surrendered_to.as_deref())?;
    Some(format!("Tregua con {foe}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Player;
    use crate::world::Room;

    #[test]
    fn muestra_la_tregua_con_quien_te_perdono() {
        let mut world = World::new();
        world.add_room(Room::new("plaza", "Plaza", "El centro."));
        world.social.sync(&Player::new("Aventurero", "plaza"));
        assert_eq!(truce(&world, "Aventurero"), None);

        if let Some(presence) = world.social.presence_mut("Aventurero") {
            presence.surrendered_to = Some("Ana".into());
        }
        assert_eq!(
            truce(&world, "Aventurero").as_deref(),
            Some("Tregua con Ana")
        );
        assert_eq!(truce(&world, "Desconocido"), None);
    }
}
