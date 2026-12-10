//! Comando: coger un ítem del suelo.

use crate::command::{Command, Context, Outcome};
use crate::contracts::ItemBonus;
use crate::ui;

pub struct Take;

impl Command for Take {
    fn name(&self) -> &str {
        "coger"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["tomar", "agarrar", "recoger", "take", "get"]
    }

    fn description(&self) -> &str {
        "Coge un ítem del suelo"
    }

    fn usage(&self) -> &str {
        "<objeto>"
    }

    fn execute(&self, ctx: &mut Context<'_>, args: &[String]) -> Outcome {
        if args.is_empty() {
            ui::error("¿Qué quieres coger? Uso: coger <objeto>");
            return Outcome::Continue;
        }
        let query = args.join(" ");
        let room_id = ctx.player.room.clone();

        let taken = ctx.world.room_mut(&room_id).and_then(|room| {
            let idx = room
                .items
                .iter()
                .position(|i| i.name.to_lowercase().contains(&query))?;
            Some(room.items.remove(idx))
        });

        match taken {
            Some(item) => {
                ui::success(&format!("Coges {}.", item.name));
                
                // Aplicar bonus si el objeto tiene
                if let Some(bonus) = item.bonus.clone() {
                    self.apply_bonus(ctx, bonus);
                }
                
                ctx.player.inventory.push(item);
            }
            None => ui::error(&format!("No hay '{}' aquí.", query)),
        }
        Outcome::Continue
    }
}

impl Take {
    /// Aplica el bonus del objeto al jugador.
    fn apply_bonus(&self, ctx: &mut Context<'_>, bonus: ItemBonus) {
        match bonus {
            ItemBonus::MaxHp(n) => {
                ctx.player.max_hp += n;
                ctx.player.hp = (ctx.player.hp + n).min(ctx.player.max_hp);
                ui::success(&format!("Tu vida máxima aumenta en {}. ¡Te sientes más fuerte!", n));
            }
            ItemBonus::HealHp(n) => {
                let healed = ctx.player.hp.min(n);
                ctx.player.hp += healed;
                ui::success(&format!("Recuperas {} de vida.", healed));
            }
            ItemBonus::Strength(n) => {
                ctx.player.strength += n;
                ui::success(&format!("Tu fuerza aumenta en {}. ¡Tus golpes hacen más daño!", n));
            }
            ItemBonus::AoE(n) => {
                // Daño real a todos los enemigos hostiles en la sala
                let room_id = ctx.player.room.clone();
                let dead_mobs = ctx.world.damage_hostiles_in(&room_id, n);
                
                if dead_mobs.is_empty() {
                    ui::success(&format!("Una onda de energía daña a los enemigos por {} puntos.", n));
                } else {
                    ui::success(&format!("¡Una onda de energía mata a {} enemigos!", dead_mobs.len()));
                    for mob in dead_mobs {
                        ui::success(&format!("{} sucumbe a tus heridas!", mob.name));
                        ctx.player.kills += 1;
                        if let Some(loot) = mob.drops.clone() {
                            ui::success(&format!("{} suelta {}.", mob.name, loot.name));
                            if let Some(room) = ctx.world.room_mut(&room_id) {
                                room.items.push(loot);
                            }
                        }
                    }
                }
            }
        }
    }
}
