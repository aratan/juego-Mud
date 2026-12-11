//! Comando: examinar algo (ítem o criatura).

use crate::command::{Command, Context, Outcome};
use crate::ui;
use crate::util::normalize;

pub struct Examine;

impl Command for Examine {
    fn name(&self) -> &str {
        "examinar"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["x", "examine", "inspector"]
    }

    fn description(&self) -> &str {
        "Examina un objeto o criatura en detalle"
    }

    fn usage(&self) -> &str {
        "<algo>"
    }

    fn execute(&self, ctx: &mut Context<'_>, args: &[String]) -> Outcome {
        if args.is_empty() {
            ui::error("¿Qué quieres examinar? Uso: examinar <objeto>");
            return Outcome::Continue;
        }
        let query = args.join(" ");
        let needle = normalize(&query);

        // 1. Ítems en el inventario.
        if let Some(item) = ctx
            .player
            .inventory
            .iter()
            .find(|i| normalize(&i.name).contains(&needle))
        {
            ui::highlight(&item.name);
            ui::text(&item.description);
            return Outcome::Continue;
        }

        // 2. Ítems en la sala.
        let room_id = ctx.player.room.clone();
        if let Some(room) = ctx.world.room(&room_id) {
            if let Some(item) = room
                .items
                .iter()
                .find(|i| normalize(&i.name).contains(&needle))
            {
                ui::highlight(&item.name);
                ui::text(&item.description);
                return Outcome::Continue;
            }
        }

        // 3. Criaturas presentes.
        for mob in ctx.world.mobs_in(&room_id) {
            if normalize(&mob.name).contains(&needle) {
                ui::highlight(&mob.name);
                ui::text(&mob.description);
                if mob.hostile {
                    ui::notice(&format!("Parece hostil. ({}/{} PS)", mob.hp, mob.max_hp));
                }
                return Outcome::Continue;
            }
        }

        ui::error(&format!("No encuentras '{}' por aquí.", query));
        Outcome::Continue
    }
}
