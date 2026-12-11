//! Comando: listar los aventureros conectados al reino.

use crate::command::{Command, Context, Outcome};
use crate::ui;

pub struct Who;

impl Command for Who {
    fn name(&self) -> &str {
        "quien"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["jugadores", "gente", "who", "online"]
    }

    fn description(&self) -> &str {
        "Lista los aventureros conectados y dónde están"
    }

    fn usage(&self) -> &str {
        ""
    }

    fn execute(&self, ctx: &mut Context<'_>, _args: &[String]) -> Outcome {
        let names = ctx.world.social.names();
        if names.is_empty() {
            ui::dim("No hay otros aventureros conectados al reino.");
            return Outcome::Continue;
        }

        ui::text("Aventureros en el reino:");
        for name in names {
            let Some(presence) = ctx.world.social.presence(&name) else {
                continue;
            };
            let room = ctx
                .world
                .room(&presence.room)
                .map(|r| r.name.clone())
                .unwrap_or_else(|| presence.room.clone());
            let you = if presence.name.eq_ignore_ascii_case(&ctx.player.name) {
                " (tú)"
            } else {
                ""
            };
            ui::text(&format!(
                "  • {}{you} — nivel {} · {}/{} PS · {} · {} oro",
                presence.name,
                presence.level,
                presence.effective_hp(),
                presence.max_hp,
                room,
                presence.gold
            ));
        }
        Outcome::Continue
    }
}
