//! Comando: salir del juego.

use crate::command::{Command, Context, Outcome};
use crate::ui;

pub struct Quit;

impl Command for Quit {
    fn name(&self) -> &str {
        "salir"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["quit", "q", "adios", "exit"]
    }

    fn description(&self) -> &str {
        "Abandona la partida"
    }

    fn usage(&self) -> &str {
        ""
    }

    fn execute(&self, ctx: &mut Context<'_>, _args: &[String]) -> Outcome {
        let _ = ctx;
        ui::text("¡Que los dioses te acompañen, aventurero!");
        Outcome::Quit
    }
}
