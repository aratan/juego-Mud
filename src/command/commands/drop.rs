//! Comando: soltar un ítem del inventario.

use crate::command::{Command, Context, Outcome};
use crate::ui;

pub struct Drop;

impl Command for Drop {
    fn name(&self) -> &str {
        "soltar"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["dejar", "drop"]
    }

    fn description(&self) -> &str {
        "Suelta un ítem de tu inventario"
    }

    fn usage(&self) -> &str {
        "<objeto>"
    }

    fn execute(&self, ctx: &mut Context<'_>, args: &[String]) -> Outcome {
        if args.is_empty() {
            ui::error("¿Qué quieres soltar? Uso: soltar <objeto>");
            return Outcome::Continue;
        }
        let query = args.join(" ");

        let idx = match ctx.player.find_item(&query) {
            Some(i) => i,
            None => {
                ui::error(&format!("No llevas '{}' encima.", query));
                return Outcome::Continue;
            }
        };

        let item = ctx.player.inventory.remove(idx);
        let room_id = ctx.player.room.clone();
        if let Some(room) = ctx.world.room_mut(&room_id) {
            room.items.push(item.clone());
        }
        ui::notice(&format!("Soltas {}.", item.name));
        Outcome::Continue
    }
}
