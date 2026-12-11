//! Comando: ranking de bajas PvP del reino.

use crate::command::{Command, Context, Outcome};
use crate::ui;

/// Sinónimos de `ranking`, compartidos con la ventana de la TUI.
pub const ALIASES: &[&str] = &["rankin", "bajas", "pvp"];

/// ¿La entrada pide el ranking? La TUI lo pinta en una ventana flotante.
pub fn matches(verb: &str) -> bool {
    verb.eq_ignore_ascii_case("ranking") || ALIASES.iter().any(|a| verb.eq_ignore_ascii_case(a))
}

pub struct Ranking;

impl Command for Ranking {
    fn name(&self) -> &str {
        "ranking"
    }

    fn aliases(&self) -> &'static [&'static str] {
        ALIASES
    }

    fn description(&self) -> &str {
        "Muestra el ranking histórico de bajas PvP, guardado en SQLite"
    }

    fn usage(&self) -> &str {
        ""
    }

    fn execute(&self, ctx: &mut Context<'_>, _args: &[String]) -> Outcome {
        let rows = ctx.world.social.ranking(10);
        if rows.is_empty() {
            ui::dim("Todavía no hay bajas PvP. Con «atacar <aventurero>» empieza la cuenta.");
            return Outcome::Continue;
        }

        ui::text("Bajas PvP del reino:");
        for (rank, (name, kills)) in rows.iter().enumerate() {
            let suffix = if *kills == 1 { "baja" } else { "bajas" };
            let me = if name.eq_ignore_ascii_case(&ctx.player.name) {
                " (tú)"
            } else {
                ""
            };
            ui::text(&format!("  {}. {name} — {kills} {suffix}{me}", rank + 1));
        }
        Outcome::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Player;
    use crate::util::Rng;
    use crate::world::{Room, World};

    #[test]
    fn muestra_las_bajas_ordenadas_y_senala_al_jugador() {
        let mut world = World::new();
        world.add_room(Room::new("plaza", "Plaza", "El centro."));
        world.social.record_duel("Ana", "Bob");
        world.social.record_duel("Ana", "Ciro");
        world.social.record_duel("Bob", "Ciro");

        let mut ana = Player::new("Ana", "plaza");
        let mut rng = Rng::new();
        let lines = {
            let ctx = &mut Context {
                player: &mut ana,
                world: &mut world,
                rng: &mut rng,
                ai: None,
            };
            crate::ui::capture(|| Ranking.execute(ctx, &[])).1
        };

        let text: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
        assert!(text.contains(&"Bajas PvP del reino:"));
        assert!(text
            .iter()
            .any(|line| line.contains("1. Ana — 2 bajas (tú)")));
        assert!(text.iter().any(|line| line.contains("2. Bob — 1 baja")));
    }

    #[test]
    fn sin_bajas_lo_dice() {
        let mut world = World::new();
        world.add_room(Room::new("plaza", "Plaza", "El centro."));
        let mut ana = Player::new("Ana", "plaza");
        let mut rng = Rng::new();
        let lines = {
            let ctx = &mut Context {
                player: &mut ana,
                world: &mut world,
                rng: &mut rng,
                ai: None,
            };
            crate::ui::capture(|| Ranking.execute(ctx, &[])).1
        };
        assert!(lines
            .iter()
            .any(|line| line.text.contains("Todavía no hay bajas")));
    }
}
