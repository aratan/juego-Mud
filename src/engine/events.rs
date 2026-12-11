//! Lo que ocurre después de cada acción: persecuciones, victoria, vida
//! ambiental de los PNJ, cierre de la partida y guardado.

use crate::ai;
use crate::command::{commands, Context};
use crate::contracts::{Ending, RunStats};
use crate::save;
use crate::ui;
use crate::world::{lock, Mob};

use super::Game;

impl Game {
    /// Persecuciones: los hostiles perseguidores se acercan una sala y,
    /// si llegan, golpean. Se resuelve al empezar el turno para que el
    /// enemigo que entra ya se pueda atacar con el comando de ese turno.
    pub(super) fn pursue(&mut self) {
        let room_id = self.player.room.clone();
        let arrivals = {
            let mut world = lock(&self.world);
            world.pursue(&room_id, &mut self.rng)
        };
        if let Some(first) = arrivals.first() {
            let hit = self.rng.range(1, first.attack + 1);
            self.player.hurt(hit);
            ui::error(&format!(
                "{} te alcanza al entrar y te hiere por {} PS.",
                first.name, hit
            ));
            for other in &arrivals[1..] {
                ui::notice(&format!("{} también entra en la sala.", other.name));
            }
        }
    }

    /// Victoria y conversaciones ambientales.
    pub(super) fn after_action(&mut self) {
        let room_id = self.player.room.clone();
        let (treasure, kingdom, friends) = {
            let world = lock(&self.world);
            (
                world.story.treasure.clone(),
                world.story.kingdom.clone(),
                world
                    .mobs_in(&room_id)
                    .into_iter()
                    .filter(|m| !m.hostile && m.is_alive())
                    .collect::<Vec<Mob>>(),
            )
        };

        // Victoria: el tesoro de la historia, en el inventario.
        if !treasure.is_empty() && self.player.find_item(&treasure).is_some() {
            ui::success(&format!("¡Has recuperado {}!", treasure));
            ui::text(&format!(
                "El reino de {} recordará tu nombre. ¡Has ganado la partida!",
                kingdom
            ));
            self.ending = Some(Ending::Victory);
            self.running = false;
            return;
        }

        // Vida ambiental: si hay dos PNJ amistosos en la sala, charlan.
        if friends.len() < 2 || !self.rng.chance(12) {
            return;
        }
        let line = {
            let world = lock(&self.world);
            match ai::chatter(&self.ai, &friends[0], &friends[1], &world, &self.player) {
                Ok(line) => line,
                Err(_) => ai::offline_chatter(&mut self.rng, &friends[0], &friends[1], &world),
            }
        };
        ui::dim(&format!("Mientras tanto: {}", line));
    }

    /// Semilla del reino que está jugando esta partida.
    pub fn seed(&self) -> u64 {
        self.world_seed
    }

    /// Estadísticas de la partida, para el epílogo.
    pub fn report(&self) -> RunStats {
        let world = lock(&self.world);
        RunStats {
            name: self.player.name.clone(),
            kingdom: world.story.kingdom.clone(),
            seed: self.world_seed,
            seconds: self.started.elapsed().as_secs(),
            turns: self.turns,
            rooms_visited: self.visited.len(),
            rooms_total: world.rooms().len(),
            kills: self.player.kills,
            level: self.player.progression.level,
            xp: self.player.progression.xp,
            xp_to_next: self.player.progression.xp_to_next(),
            gold: self.player.gold(),
        }
    }

    /// Primer vistazo de la partida: presenta la sala y a su compañía.
    pub fn look_around(&mut self) {
        self.announce_company();
        let mut world = lock(&self.world);
        let ctx = &mut Context {
            player: &mut self.player,
            world: &mut world,
            rng: &mut self.rng,
            ai: Some(&self.ai),
        };
        commands::look::look_around(ctx);
    }

    /// Cierra la partida por muerte y borra el guardado: continuar tras
    /// morir sería volver atrás y quitarle peso a las decisiones.
    pub(super) fn finish(&mut self, line: &str) {
        self.leave_realm();
        ui::error(line);
        ui::dim("El reino sigue su curso sin ti.");
        self.ending = Some(Ending::Death);
        self.running = false;
        save::clear();
    }

    /// Guarda la partida en disco. Un fallo no interrumpe el juego.
    pub(super) fn persist(&mut self) {
        let snapshot = {
            let world = lock(&self.world);
            save::SaveGame::capture(
                self.world_seed,
                &world,
                &self.player,
                &self.visited,
                self.turns,
            )
        };
        if let Err(e) = save::write(&snapshot) {
            if !self.save_warned {
                self.save_warned = true;
                ui::dim(&format!("No se pudo guardar la partida: {e}"));
            }
        }
    }
}
