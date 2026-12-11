//! Comando: usar un objeto del inventario.
//!
//! El efecto lo define `ItemBonus`; el objeto se consume excepto si no
//! tiene ninguno, en cuyo caso se queda en la mochila.

use crate::command::{Command, Context, Outcome};
use crate::contracts::ItemBonus;
use crate::ui;

pub struct Use;

impl Command for Use {
    fn name(&self) -> &str {
        "usar"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["utilizar", "beber", "use"]
    }

    fn description(&self) -> &str {
        "Usa un objeto del inventario (pociones, bombas…)"
    }

    fn usage(&self) -> &str {
        "<objeto>"
    }

    fn execute(&self, ctx: &mut Context<'_>, args: &[String]) -> Outcome {
        if args.is_empty() {
            ui::error("¿Qué quieres usar? Uso: usar <objeto>");
            return Outcome::Continue;
        }
        let query = args.join(" ");
        let Some(idx) = ctx.player.find_item(&query) else {
            ui::error(&format!("No llevas ningún «{}».", query));
            return Outcome::Continue;
        };

        let item = ctx.player.inventory.remove(idx);

        // Una curación a vida llena no gasta el objeto.
        if matches!(item.bonus, Some(ItemBonus::HealHp(_)))
            && ctx.player.hp() >= ctx.player.max_hp()
        {
            let name = item.name.clone();
            ctx.player.inventory.insert(idx, item);
            ui::dim(&format!("Ya estabas al máximo de vida; guardas {}.", name));
            return Outcome::Continue;
        }

        let Some(bonus) = item.bonus.clone() else {
            let name = item.name.clone();
            ctx.player.inventory.insert(idx, item);
            ui::error(&format!("{} no tiene ningún efecto.", name));
            return Outcome::Continue;
        };

        ui::notice(&format!("Usas {}.", item.name));
        apply_bonus(ctx, bonus);
        Outcome::Continue
    }
}

/// Aplica el efecto de un objeto al jugador o a la sala.
pub(super) fn apply_bonus(ctx: &mut Context<'_>, bonus: ItemBonus) {
    match bonus {
        ItemBonus::MaxHp(n) => {
            ctx.player.add_max_hp(n);
            ui::success(&format!(
                "Tu vida máxima sube {} ({}/{} PS).",
                n,
                ctx.player.hp(),
                ctx.player.max_hp()
            ));
        }
        ItemBonus::HealHp(n) => {
            let healed = ctx.player.heal(n);
            if healed == 0 {
                ui::dim("Ya estabas al máximo de vida.");
            } else {
                ui::success(&format!(
                    "Recuperas {} de vida ({}/{}).",
                    healed,
                    ctx.player.hp(),
                    ctx.player.max_hp()
                ));
            }
        }
        ItemBonus::Strength(n) => {
            ctx.player.add_strength(n);
            ui::success(&format!(
                "Tu fuerza sube {} (ahora {}). ¡Tus golpes pesan más!",
                n,
                ctx.player.strength()
            ));
        }
        ItemBonus::AoE(n) => {
            let room_id = ctx.player.room.clone();
            let dead = ctx.world.damage_hostiles_in(&room_id, n);
            ui::success(&format!(
                "Una onda de energía golpea a los hostiles por {} puntos.",
                n
            ));
            for mob in dead {
                ui::success(&format!("{} sucumbe.", mob.name));
                ctx.player.kills += 1;
                if let Some(loot) = mob.drops {
                    ui::success(&format!("{} suelta {}.", mob.name, loot.name));
                    if let Some(room) = ctx.world.room_mut(&room_id) {
                        room.items.push(loot);
                    }
                }
            }
        }
    }
}
