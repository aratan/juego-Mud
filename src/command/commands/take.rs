//! Comando: coger un ítem del suelo.

use crate::command::{Command, Context, Outcome};
use crate::ui;
use crate::util::normalize;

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
        let needle = normalize(&query);
        let room_id = ctx.player.room.clone();

        let taken = ctx.world.room_mut(&room_id).and_then(|room| {
            let idx = room
                .items
                .iter()
                .position(|i| normalize(&i.name).contains(&needle))?;
            Some(room.items.remove(idx))
        });

        match taken {
            Some(item) => {
                ui::success(&format!("Coges {}.", item.name));
                if let Some(bonus) = &item.bonus {
                    ui::dim(&format!("Puedes usarlo: {}.", bonus.description()));
                }
                ctx.player.inventory.push(item);
            }
            None => ui::error(&format!("No hay '{}' aquí.", query)),
        }
        Outcome::Continue
    }
}
