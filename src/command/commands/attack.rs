//! Comando: atacar a un enemigo de la sala.

use crate::command::{Command, Context, Outcome};
use crate::ui;
use crate::util::normalize;

pub struct Attack;

impl Command for Attack {
    fn name(&self) -> &str {
        "atacar"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["matar", "luchar", "pelear", "kill", "attack"]
    }

    fn description(&self) -> &str {
        "Ataca a una criatura o a otro aventurero de la sala"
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
        if let Some(outcome) = super::duel::try_attack(ctx, &query) {
            return outcome;
        }
        let needle = normalize(&query);
        let room_id = ctx.player.room.clone();
        let mobs = ctx.world.mobs_in(&room_id);

        let victim = mobs
            .iter()
            .find(|m| m.hostile && normalize(&m.name).contains(&needle));

        let mut victim = match victim {
            Some(m) => m.clone(),
            None => {
                ui::error(&format!("No hay ningún enemigo de «{}» aquí.", query));
                return Outcome::Continue;
            }
        };

        // ── Golpe del jugador ──────────────────────────────────────────
        // La fuerza ya incluye lo que hayan aportado los objetos usados.
        let damage = ctx.rng.range(2, 5) + ctx.player.strength();
        victim.hp -= damage;
        ui::notice(&format!(
            "¡Impactas a {} con {} puntos de daño!",
            victim.name, damage
        ));

        if !victim.is_alive() {
            ui::success(&format!("¡{} cae derrotado!", victim.name));
            ctx.player.kills += 1;
            // La experiencia se paga con la vida del enemigo: los duros
            // dan más, y el nivel sube con lo que se pelea, no con lo
            // que se esquiva.
            let xp = (victim.max_hp / 2 + 3).max(1) as u32;
            let levels = ctx.player.gain_xp(xp);
            // La bolsa paga el riesgo: las criaturas duras sueltan más oro.
            let purse = (victim.max_hp / 3 + 2).max(1) as u32;
            ctx.player.add_gold(purse);
            ui::dim(&format!(
                "+{xp} XP · +{purse} oro · {}",
                ctx.player.progression.label()
            ));
            if levels > 0 {
                ui::success(&format!(
                    "✦ Subes de nivel: ahora eres nivel {} (+4 PS, +1 fuerza).",
                    ctx.player.level()
                ));
            }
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
            ctx.player.hp()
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
