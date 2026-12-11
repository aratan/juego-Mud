//! Comando: inventario y estado del jugador.

use crate::command::{Command, Context, Outcome};
use crate::ui;

pub struct Inventory;

impl Command for Inventory {
    fn name(&self) -> &str {
        "inventario"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["inv", "inventory", "i", "equipo"]
    }

    fn description(&self) -> &str {
        "Muestra lo que llevas encima y tu estado"
    }

    fn usage(&self) -> &str {
        ""
    }

    fn execute(&self, ctx: &mut Context<'_>, _args: &[String]) -> Outcome {
        let p: &crate::player::Player = ctx.player;
        ui::highlight(&format!("{} — {} PS (máx. {})", p.name, p.hp(), p.max_hp()));
        if p.inventory.is_empty() {
            ui::text("No llevas nada encima.");
        } else {
            ui::text("Llevas:");
            for item in &p.inventory {
                let effect = item
                    .bonus
                    .as_ref()
                    .map(|b| format!(" · {}", b.description()))
                    .unwrap_or_default();
                ui::text(&format!(
                    "  • {} (valor: {}){}",
                    item.name, item.value, effect
                ));
            }
            ui::dim(&format!("Valor total: {}", p.carried_value()));
        }
        ui::dim(&format!("Oro: {}", p.gold()));
        if p.kills > 0 {
            ui::dim(&format!("Enemigos derrotados: {}", p.kills));
        }
        Outcome::Continue
    }
}
