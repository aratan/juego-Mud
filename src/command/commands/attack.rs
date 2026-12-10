//! Comando: atacar a un enemigo de la sala.

use crate::command::{Command, Context, Outcome};
use crate::ui;

pub struct Attack;

impl Command for Attack {
    fn name(&self) -> &str {
        "atacar"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["matar", "luchar", "pelear", "kill", "attack"]
    }

    fn description(&self) -> &str {
        "Ataca a un enemigo de la sala"
    }

    fn usage(&self) -> &str {
        "<enemigo>"
    }

    fn execute(&self, ctx: &mut Context<'_>, args: &[String]) -> Outcome {
        if args.is_empty() {
            ui::error("¿A quién quieres atacar? Uso: atacar <enemigo>");
            return Outcome::Continue;
        }
        let query = args.join(" ");
        let room_id = ctx.player.room.clone();
        let mobs = ctx.world.mobs_in(&room_id);

        let victim = mobs
            .iter()
            .find(|m| m.hostile && m.name.to_lowercase().contains(&query));

        let mut victim = match victim {
            Some(m) => m.clone(),
            None => {
                ui::error(&format!("No hay ningún enemigo de «{}» aquí.", query));
                return Outcome::Continue;
            }
        };

        // ── Golpe del jugador ──────────────────────────────────────────
        let bonus = if ctx
            .player
            .inventory
            .iter()
            .any(|i| i.name.contains("espada"))
        {
            3
        } else {
            0
        };
        let damage = ctx.rng.range(2, 5) + ctx.player.strength + bonus;
        victim.hp -= damage;
        ui::notice(&format!(
            "¡Impactas a {} con {} puntos de daño!",
            victim.name, damage
        ));

        if !victim.is_alive() {
            ui::success(&format!("¡{} cae derrotado!", victim.name));
            ctx.player.kills += 1;
            ctx.world.remove_mob(&victim.id);
            if let Some(loot) = victim.drops.clone() {
                ui::success(&format!("{} suelta {}.", victim.name, loot.name));
                if let Some(room) = ctx.world.room_mut(&room_id) {
                    room.items.push(loot);
                }
            }
            return Outcome::Continue;
        }

        // ── Contraataque ───────────────────────────────────────────────
        ctx.world.replace_mob(victim.clone());
        let counter = ctx.rng.range(1, victim.attack + 1);
        ctx.player.hurt(counter);
        ui::error(&format!(
            "{} contraataca y te hiere por {} puntos. (Tus PS: {})",
            victim.name,
            counter,
            ctx.player.hp.max(0)
        ));

        if ctx.player.is_dead() {
            ui::error(&format!(
                "…tus heridas son mortales. {} te ha vencido.",
                victim.name
            ));
        }
        Outcome::Continue
    }
}
