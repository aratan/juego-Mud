//! Turno del jugador: comandos locales o reenviados a otra simulación.

use crate::command::{self, Context, Outcome};
use crate::save;
use crate::world::lock;

use super::Game;

impl Game {
    /// Busca y ejecuta un comando (también direcciones sueltas).
    pub fn dispatch(&mut self, verb: &str, args: Vec<String>) {
        if self.online {
            self.dispatch_remote(verb, &args);
            return;
        }
        // Descubrimiento P2P: se consulta antes de ejecutar comandos del mundo.
        if verb.eq_ignore_ascii_case("reinos") {
            self.list_peers();
            return;
        }
        if verb.eq_ignore_ascii_case("conectar") {
            self.connect_from_list(&args);
            return;
        }
        self.turns += 1;

        // Lo que otros hayan hecho contra el aventurero local (regalos,
        // trato, PvP) se aplica al empezar su turno.
        self.apply_presence();
        if self.player.is_dead() {
            self.finish("Tus heridas son mortales. La aventura termina aquí.");
            return;
        }

        // La persecución se resuelve antes del comando: quien entra en la
        // sala en este turno ya puede ser atacado en el mismo turno.
        self.pursue();
        if self.player.is_dead() {
            self.finish("Un enemigo te alcanzó por la espalda. La aventura termina aquí.");
            return;
        }

        let outcome = {
            let mut world = lock(&self.world);
            let ctx = &mut Context {
                player: &mut self.player,
                world: &mut world,
                rng: &mut self.rng,
                ai: Some(&self.ai),
            };
            command::run(&self.commands, ctx, verb, &args)
        };

        if outcome == Outcome::Quit {
            // Salir a propósito conserva la partida para continuarla.
            self.persist();
            self.leave_realm();
            self.running = false;
            return;
        }

        if self.player.is_dead() {
            self.finish("Caes rendido en el suelo… Tu aventura ha terminado.");
            return;
        }

        self.after_action();
        self.visited.insert(self.player.room.clone());
        // Entrar o salir del portal conecta o desconecta del reino.
        self.refresh_online();

        if self.player.is_dead() {
            self.finish("Tus heridas son mortales. La aventura termina aquí.");
            return;
        }
        if !self.running {
            // Victoria: la partida se cierra y no se puede reanudar.
            save::clear();
            self.leave_realm();
            return;
        }
        self.persist();
    }

    /// Con el portal conectado, los comandos viajan a la otra simulación.
    fn dispatch_remote(&mut self, verb: &str, args: &[String]) {
        self.turns += 1;
        if verb.eq_ignore_ascii_case("desconectar") {
            self.disconnect("Te desconectas del reino compartido.");
            return;
        }
        if verb.eq_ignore_ascii_case("salir") {
            self.persist();
            self.leave_realm();
            self.running = false;
            return;
        }
        let line = if args.is_empty() {
            verb.to_string()
        } else {
            format!("{verb} {}", args.join(" "))
        };
        self.send_remote(&line);
    }
}
