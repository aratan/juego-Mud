//! Comando: moverse por el mundo.

use crate::command::{Command, Context, Outcome};
use crate::ui;
use crate::world::Direction;

use super::look::look_around;

pub struct Go;

impl Command for Go {
    fn name(&self) -> &str {
        "ir"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["moverse", "go", "move"]
    }

    fn description(&self) -> &str {
        "Muévete en una dirección (n, s, e, o, arriba, abajo)"
    }

    fn usage(&self) -> &str {
        "<dirección>"
    }

    fn execute(&self, ctx: &mut Context<'_>, args: &[String]) -> Outcome {
        if args.is_empty() {
            ui::error("¿A dónde? Uso: ir <norte|sur|este|oeste|arriba|abajo>");
            return Outcome::Continue;
        }
        let dir = match Direction::from_str(&args[0]) {
            Some(d) => d,
            None => {
                ui::error(&format!("«{}» no es una dirección válida.", args[0]));
                return Outcome::Continue;
            }
        };

        let room_id = ctx.player.room.clone();
        let target = ctx
            .world
            .room(&room_id)
            .and_then(|room| room.exits.get(&dir).cloned());

        match target {
            Some(target) => {
                ctx.player.room = target;
                ui::notice(&format!("Te mueves hacia el {}.", dir));
                look_around(ctx);
            }
            None => ui::error(&format!("No hay salida hacia el {}.", dir)),
        }
        Outcome::Continue
    }
}
