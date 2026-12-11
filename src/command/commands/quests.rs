//! Comando: diario de misiones.

use crate::command::{Command, Context, Outcome};
use crate::ui;
use crate::world::quest::Kind;

pub struct Quests;

impl Command for Quests {
    fn name(&self) -> &str {
        "misiones"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["diario", "objetivos", "quests"]
    }

    fn description(&self) -> &str {
        "Muestra la aventura principal y las secundarias"
    }

    fn usage(&self) -> &str {
        ""
    }

    fn execute(&self, ctx: &mut Context<'_>, _args: &[String]) -> Outcome {
        let entries = ctx.player.quests.entries();
        if entries.is_empty() {
            ui::dim("Todavía no sabes nada del reino. Habla con alguien.");
            return Outcome::Continue;
        }

        let mut group = None;
        for entry in entries {
            if group != Some(entry.kind) {
                group = Some(entry.kind);
                match entry.kind {
                    Kind::Main => ui::highlight("Aventura principal:"),
                    Kind::Side => ui::highlight("Secundarias:"),
                }
            }
            let mark = if entry.done { "✔" } else { "○" };
            ui::text(&format!("  {} {}", mark, entry.title));
            if let Some(goal) = entry.objective {
                ui::dim(&format!("     → {}", goal));
            }
        }
        Outcome::Continue
    }
}
