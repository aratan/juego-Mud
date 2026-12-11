//! Comando: huir de un combate.
//!
//! Escapar tiene éxito la mayoría de las veces, pero si sale mal el
//! enemigo aprovecha para golpear. Es la salida cuando los PS van justos.

use crate::command::{Command, Context, Outcome};
use crate::ui;

use super::look::look_around;

pub struct Flee;

impl Command for Flee {
    fn name(&self) -> &str {
        "huir"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["escapar", "correr", "flee", "run"]
    }

    fn description(&self) -> &str {
        "Huye a una salida al azar (puede salir mal)"
    }

    fn usage(&self) -> &str {
        ""
    }

    fn execute(&self, ctx: &mut Context<'_>, _args: &[String]) -> Outcome {
        let room_id = ctx.player.room.clone();
        let hostile = ctx
            .world
            .mobs_in(&room_id)
            .into_iter()
            .find(|m| m.hostile && m.is_alive());

        let Some(enemy) = hostile else {
            ui::error("No hay ningún enemigo del que huir.");
            return Outcome::Continue;
        };

        let exits: Vec<String> = ctx
            .world
            .room(&room_id)
            .map(|r| r.exits.values().cloned().collect())
            .unwrap_or_default();
        if exits.is_empty() {
            ui::error("Estás acorralado: no hay salidas.");
            return Outcome::Continue;
        }

        if ctx.rng.chance(65) {
            let idx = (ctx.rng.next_u64() % exits.len() as u64) as usize;
            ctx.player.room = exits[idx].clone();
            ui::success("Logras escabullirte entre el polvo.");
            look_around(ctx);
        } else {
            let damage = ctx.rng.range(1, enemy.attack);
            ctx.player.hurt(damage);
            ui::error(&format!(
                "{} te corta el paso y te hiere por {} (PS: {}).",
                enemy.name,
                damage,
                ctx.player.hp()
            ));
        }
        Outcome::Continue
    }
}
