//! Selector de simulaciones que aparece al entrar en el Portal del Reino.
//!
//! Se puede escribir para filtrar por reino, dirección o jugadores: cada
//! palabra busca en el texto y un número (o `N+`) exige al menos N jugadores.

use ratatui::{
    layout::Rect,
    style::{Color, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Clear, Paragraph},
    Frame,
};

use crate::net::discovery::Peer;
use crate::net::protocol::Metrics;

use super::app::App;

mod metrics;
#[cfg(test)]
mod tests;

/// Lista navegable de simulaciones descubiertas.
pub struct Menu {
    pub peers: Vec<Peer>,
    pub selected: usize,
    /// Dirección del servidor propio, para marcarlo en la lista.
    pub home: String,
    /// Texto de búsqueda escrito por el jugador.
    pub filter: String,
    /// Token que se está escribiendo para una sala cerrada.
    pub token: Option<String>,
    /// Últimas métricas del relay y si se muestra el panel.
    pub metrics: Option<Metrics>,
    pub show_metrics: bool,
}

impl Menu {
    pub fn new(peers: Vec<Peer>, home: String) -> Self {
        Self {
            peers,
            selected: 0,
            home,
            filter: String::new(),
            token: None,
            metrics: None,
            show_metrics: false,
        }
    }

    pub fn toggle_metrics(&mut self) {
        self.show_metrics = !self.show_metrics;
    }

    /// Pide el token de la sala seleccionada.
    pub fn ask_token(&mut self) {
        self.token = Some(String::new());
    }

    pub fn push_token(&mut self, c: char) {
        if let Some(token) = self.token.as_mut() {
            if !c.is_control() && token.chars().count() < 64 {
                token.push(c);
            }
        }
    }

    pub fn pop_token(&mut self) {
        if let Some(token) = self.token.as_mut() {
            token.pop();
        }
    }

    pub fn cancel_token(&mut self) {
        self.token = None;
    }

    pub fn up(&mut self) {
        let visible = self.visible();
        if let Some(position) = visible.iter().position(|index| *index == self.selected) {
            self.selected = visible[position.saturating_sub(1)];
        } else if let Some(first) = visible.first() {
            self.selected = *first;
        }
    }

    pub fn down(&mut self) {
        let visible = self.visible();
        if let Some(position) = visible.iter().position(|index| *index == self.selected) {
            self.selected = visible[(position + 1).min(visible.len() - 1)];
        } else if let Some(first) = visible.first() {
            self.selected = *first;
        }
    }

    pub fn selected_peer(&self) -> Option<Peer> {
        if !self.visible().contains(&self.selected) {
            return None;
        }
        self.peers.get(self.selected).cloned()
    }

    pub fn push_filter(&mut self, c: char) {
        if !c.is_control() && self.filter.chars().count() < 48 {
            self.filter.push(c);
            self.select_first_visible();
        }
    }

    pub fn pop_filter(&mut self) {
        self.filter.pop();
        self.select_first_visible();
    }

    pub fn clear_filter(&mut self) {
        self.filter.clear();
    }

    /// Índices que pasan el filtro actual.
    pub fn visible(&self) -> Vec<usize> {
        let (text, min_players) = criteria(&self.filter);
        self.peers
            .iter()
            .enumerate()
            .filter(|(_, peer)| {
                let haystack = format!("{} {}", peer.kingdom, peer.addr).to_lowercase();
                text.split_whitespace().all(|word| haystack.contains(word))
                    && min_players.is_none_or(|min| peer.players >= min)
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// Vuelve a pintar la lista conservando la elección si sigue existiendo.
    pub fn refresh(&mut self, peers: Vec<Peer>) {
        let chosen = self.peers.get(self.selected).map(|peer| peer.addr.clone());
        self.peers = peers;
        self.selected = chosen
            .and_then(|addr| self.peers.iter().position(|peer| peer.addr == addr))
            .filter(|index| {
                let (text, min_players) = criteria(&self.filter);
                let peer = &self.peers[*index];
                let haystack = format!("{} {}", peer.kingdom, peer.addr).to_lowercase();
                text.split_whitespace().all(|word| haystack.contains(word))
                    && min_players.is_none_or(|min| peer.players >= min)
            })
            .unwrap_or_else(|| self.visible().first().copied().unwrap_or(0));
    }

    fn select_first_visible(&mut self) {
        if let Some(first) = self.visible().first() {
            self.selected = *first;
        }
    }
}

/// Separa el texto libre del mínimo de jugadores (`2`, `3+`).
fn criteria(filter: &str) -> (String, Option<u32>) {
    let mut words = Vec::new();
    let mut min_players = None;
    for token in filter.split_whitespace() {
        let digits = token.strip_suffix('+').unwrap_or(token);
        if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
            if let Ok(value) = digits.parse() {
                min_players = Some(value);
                continue;
            }
        }
        words.push(token.to_lowercase());
    }
    (words.join(" "), min_players)
}

/// Dibuja el selector centrado sobre el resto de la interfaz.
pub(super) fn render(f: &mut Frame, app: &App) {
    let Some(menu) = &app.portal else {
        return;
    };
    let area = f.area();
    if menu.show_metrics {
        metrics::render(f, menu, area);
        return;
    }
    let width = area.width.saturating_sub(4).clamp(24, 78);
    let visible = menu.visible();
    let rows = visible.len().clamp(1, 12) as u16;
    let height = (rows + 5).min(area.height.saturating_sub(2));
    let popup = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );

    let mut lines = vec![Line::from(Span::styled(
        "Elige a qué simulación entrar:",
        Style::new().fg(Color::Cyan).bold(),
    ))];
    if !menu.filter.is_empty() {
        lines.push(Line::from(vec![
            Span::styled("Filtro: ", Style::new().fg(Color::DarkGray)),
            Span::styled(menu.filter.clone(), Style::new().fg(Color::Yellow)),
        ]));
    }
    if visible.is_empty() {
        lines.push(Line::from(Span::styled(
            "Ninguna simulación coincide con el filtro.",
            Style::new().fg(Color::DarkGray),
        )));
    }
    for index in visible.iter().take(12) {
        let peer = &menu.peers[*index];
        let chosen = *index == menu.selected;
        let own = if peer.addr == menu.home {
            " · este servidor"
        } else {
            ""
        };
        let relay = if peer.relay.is_empty() {
            String::new()
        } else {
            format!(" · relay {} libres", peer.free)
        };
        let lock = if peer.locked { " · con token" } else { "" };
        let text = format!(
            " {} {}{} · {} · #{} · {} jug.{}{}",
            if chosen { "▸" } else { " " },
            peer.kingdom,
            own,
            peer.addr,
            peer.seed,
            peer.players,
            relay,
            lock
        );
        let style = if chosen {
            Style::new().fg(Color::Black).bg(Color::Cyan).bold()
        } else {
            Style::new()
        };
        lines.push(Line::from(Span::styled(
            super::draw::truncate(&text, width as usize - 2),
            style,
        )));
    }
    lines.push(Line::from(""));
    if let Some(token) = &menu.token {
        lines.push(Line::from(vec![
            Span::styled("Token de la sala: ", Style::new().fg(Color::DarkGray)),
            Span::styled(
                "•".repeat(token.chars().count()),
                Style::new().fg(Color::Yellow),
            ),
        ]));
        lines.push(Line::from(Span::styled(
            "Intro conectar · Esc cancelar",
            Style::new().fg(Color::DarkGray),
        )));
    } else {
        lines.push(Line::from(Span::styled(
            "↑/↓ elegir · Intro conectar · escribe para filtrar (reino, 2+)",
            Style::new().fg(Color::DarkGray),
        )));
        lines.push(Line::from(Span::styled(
            "⌫ borrar · F5 actualizar · Esc limpiar/volver",
            Style::new().fg(Color::DarkGray),
        )));
    }

    let block = Block::bordered().title(" Portal del Reino · simulaciones ");
    f.render_widget(Clear, popup);
    f.render_widget(Paragraph::new(lines).block(block), popup);
}
