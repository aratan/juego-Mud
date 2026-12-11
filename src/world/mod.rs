//! Modelo del mundo: contenedor de salas, ítems, mobs, reloj, clima
//! y la historia generada para la partida.

pub mod environment;
pub mod generator;
pub mod item;
pub mod market;
pub mod mob;
pub mod quest;
pub mod room;
pub mod social;
pub mod story;

mod pursuit;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use crate::player::Player;
use crate::util::Rng;

pub use environment::{Clock, Weather};
pub use item::Item;
pub use market::Market;
pub use mob::Mob;
pub use quest::QuestLog;
pub use room::{Direction, Room};
pub use social::Social;
pub use story::Story;

/// Bloquea el mundo compartido. Recupera el contenido aunque otro hilo
/// haya entrado en pánico con el candado tomado.
pub fn lock(world: &Arc<Mutex<World>>) -> MutexGuard<'_, World> {
    world.lock().unwrap_or_else(|e| e.into_inner())
}

/// Contenedor principal del mundo del juego.
pub struct World {
    /// Semilla con la que se generó el reino.
    pub seed: u64,
    rooms: HashMap<String, Room>,
    mobs: Vec<Mob>,
    start: String,
    /// Reloj del mundo (da contexto a la IA).
    pub clock: Clock,
    /// Clima actual (da contexto a la IA).
    pub weather: Weather,
    /// Historia generada para esta partida.
    pub story: Story,
    /// Sala que hace de portal al reino compartido (vacía = sin portal).
    portal: String,
    /// Aventureros conectados, chat y tratos (multijugador TCP).
    pub social: Social,
    /// Ofertas pendientes del mercado entre aventureros.
    pub market: Market,
}

impl World {
    pub fn new() -> Self {
        World {
            seed: 0,
            rooms: HashMap::new(),
            mobs: Vec::new(),
            start: String::new(),
            portal: String::new(),
            clock: Clock::new(8),
            weather: Weather::Despejado,
            story: Story::default(),
            social: Social::default(),
            market: Market::default(),
        }
    }

    pub fn add_room(&mut self, room: Room) {
        self.rooms.insert(room.id.clone(), room);
    }

    /// Sala del portal al reino compartido (cadena vacía si no hay).
    pub fn portal(&self) -> &str {
        &self.portal
    }

    pub fn set_portal(&mut self, id: &str) {
        self.portal = id.to_string();
    }

    pub fn add_mob(&mut self, mob: Mob) {
        self.mobs.push(mob);
    }

    /// Elimina un mob por id (p. ej. al morir).
    pub fn remove_mob(&mut self, id: &str) {
        self.mobs.retain(|m| m.id != id);
    }

    /// `true` si sigue vivo alguien con ese nombre (lo usan las misiones).
    pub fn has_mob(&self, name: &str) -> bool {
        self.mobs.iter().any(|m| m.name == name)
    }

    /// Copia de todas las criaturas (para guardar la partida).
    pub fn mobs(&self) -> &[Mob] {
        &self.mobs
    }

    /// Sustituye las criaturas (al cargar una partida).
    pub fn set_mobs(&mut self, mobs: Vec<Mob>) {
        self.mobs = mobs;
    }

    /// Restaura el reloj del mundo.
    pub fn set_clock(&mut self, clock: Clock) {
        self.clock = clock;
    }

    /// Restaura el clima del mundo.
    pub fn set_weather(&mut self, weather: Weather) {
        self.weather = weather;
    }

    /// Reemplaza los datos de un mob existente (p. ej. sus PS tras
    /// recibir un golpe) o lo añade si no existía.
    pub fn replace_mob(&mut self, mob: Mob) {
        match self.mobs.iter_mut().position(|m| m.id == mob.id) {
            Some(idx) => self.mobs[idx] = mob,
            None => self.mobs.push(mob),
        }
    }

    pub fn set_start(&mut self, room_id: &str) {
        self.start = room_id.to_string();
    }

    pub fn start(&self) -> &str {
        &self.start
    }

    pub fn room(&self, id: &str) -> Option<&Room> {
        self.rooms.get(id)
    }

    pub fn room_mut(&mut self, id: &str) -> Option<&mut Room> {
        self.rooms.get_mut(id)
    }

    /// Devuelve una copia de los mobs presentes en una sala.
    pub fn mobs_in(&self, room_id: &str) -> Vec<Mob> {
        self.mobs
            .iter()
            .filter(|m| m.room_id == room_id)
            .cloned()
            .collect()
    }

    /// Aplica daño a todos los mobs hostiles de una sala.
    /// Devuelve los mobs que murieron (para soltar botín).
    pub fn damage_hostiles_in(&mut self, room_id: &str, damage: i32) -> Vec<Mob> {
        let mut dead = Vec::new();
        for mob in self.mobs.iter_mut() {
            if mob.room_id == room_id && mob.hostile {
                mob.hp = (mob.hp - damage).max(0);
                if mob.hp <= 0 {
                    dead.push(mob.clone());
                }
            }
        }
        // Eliminar los muertos
        self.mobs.retain(|m| m.hp > 0);
        dead
    }

    /// Devuelve todas las salas ordenadas por id (para dibujar el mapa
    /// de forma estable entre fotogramas).
    pub fn rooms(&self) -> Vec<(String, Room)> {
        let mut rooms: Vec<(String, Room)> = self
            .rooms
            .iter()
            .map(|(id, r)| (id.clone(), r.clone()))
            .collect();
        rooms.sort_by(|a, b| a.0.cmp(&b.0));
        rooms
    }

    /// Avanza el mundo: reloj, posible cambio de clima y deambular de
    /// los PNJ amistosos hacia salas vecinas. Devuelve el nuevo clima
    /// si acaba de cambiar.
    pub fn tick(&mut self, rng: &mut Rng, minutes: u32) -> Option<Weather> {
        self.clock.advance(minutes);
        let old = self.weather;
        self.weather.advance(rng);

        // Los PNJ amistosos deambulan: «se acercan» unos de otros.
        for mob in &mut self.mobs {
            if mob.hostile || !rng.chance(6) {
                continue;
            }
            let targets: Vec<String> = self
                .rooms
                .get(&mob.room_id)
                .map(|r| r.exits.values().cloned().collect())
                .unwrap_or_default();
            if targets.is_empty() {
                continue;
            }
            let idx = (rng.next_u64() % targets.len() as u64) as usize;
            mob.room_id = targets[idx].clone();
        }

        if self.weather != old {
            Some(self.weather)
        } else {
            None
        }
    }

    /// Resumen de la situación actual del reino, para los prompts de la IA.
    pub fn situation(&self, player: &Player) -> String {
        let hostiles = self
            .mobs
            .iter()
            .filter(|m| m.hostile && m.is_alive())
            .count();
        let mut s = format!("Reino de {}.", self.story.kingdom);
        if player
            .inventory
            .iter()
            .any(|i| i.name == self.story.treasure)
        {
            s.push_str(" El aventurero ha recuperado el tesoro.");
        } else if !self.story.treasure.is_empty() {
            s.push_str(&format!(
                " {} descansa custodiado por {} en una sala del reino.",
                Self::capitalize_first(&self.story.treasure),
                self.story.guardian
            ));
        }
        s.push_str(&format!(" Quedan {} criaturas hostiles.", hostiles));
        s
    }

    /// Pone en mayúscula la primera letra (para empezar una frase con un
    /// nombre que se genera en minúscula, como «el Diario…»).
    fn capitalize_first(text: &str) -> String {
        let mut chars = text.chars();
        match chars.next() {
            Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            None => String::new(),
        }
    }
}
