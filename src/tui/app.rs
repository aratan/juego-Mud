//! Estado de la interfaz: línea de entrada, registro visible y mapa explorado.

use std::collections::HashSet;
use std::time::Instant;

use crate::command;
use crate::engine::Game;
use crate::ui::{self, LogEntry};

use crate::sprite::SpriteSet;

use super::portal::Menu;

/// Límite de entradas conservadas en la crónica.
const MAX_LOG: usize = 2000;

pub struct App {
    /// Texto de la línea de entrada actual.
    pub input: String,
    /// Registro de mensajes a mostrar (se acumula y se recorta).
    pub log: Vec<LogEntry>,
    /// Líneas desplazadas hacia arriba desde el final (0 = abajo del todo).
    pub scroll: usize,
    /// Salas que el jugador ya ha visitado (para el mapa).
    pub visited: HashSet<String>,
    /// Sprites compartidos, cargados una sola vez por proceso.
    pub sprites: &'static SpriteSet,
    /// Hasta cuándo se muestra la ventana del ranking.
    pub ranking_until: Option<Instant>,
    /// Selector de simulaciones del portal, si está abierto.
    pub portal: Option<Menu>,
}

impl App {
    pub fn new(game: &Game) -> Self {
        let mut visited = HashSet::new();
        visited.insert(game.player().room.clone());
        App {
            input: String::new(),
            log: Vec::new(),
            scroll: 0,
            visited,
            sprites: SpriteSet::shared(),
            ranking_until: None,
            portal: None,
        }
    }

    /// Vacía el registro global de `ui` hacia la crónica y marca la sala
    /// actual como visitada en el mapa.
    pub fn drain(&mut self, game: &Game) {
        self.log.extend(ui::drain_log());
        if self.log.len() > MAX_LOG {
            let extra = self.log.len() - MAX_LOG;
            self.log.drain(..extra);
            self.scroll = self.scroll.saturating_sub(extra);
        }
        self.visited.insert(game.player().room.clone());
    }

    pub fn scroll_up(&mut self, lines: usize) {
        self.scroll = self.scroll.saturating_add(lines);
    }

    pub fn scroll_down(&mut self, lines: usize) {
        self.scroll = self.scroll.saturating_sub(lines);
    }

    /// Convierte la línea de entrada en un comando y limpia la entrada.
    /// Devuelve `None` si la línea está vacía.
    pub fn submit(&mut self) -> Option<(String, Vec<String>)> {
        let line = std::mem::take(&mut self.input);
        command::parse(&line).map(|(verb, args)| {
            self.scroll = 0;
            (verb, args)
        })
    }

    /// Abre la ventana del ranking durante unos segundos.
    pub fn show_ranking_at(&mut self, now: Instant) {
        self.ranking_until = Some(now + super::ranking::LINGER);
    }

    /// Abre el selector del portal con las simulaciones conocidas ahora.
    pub fn open_portal(&mut self, game: &Game) {
        self.portal = Some(Menu::new(
            game.portal_choices(),
            game.home_addr().to_string(),
        ));
    }
}
