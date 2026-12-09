//! Comando: tiempo (reloj, clima y momento del día en el reino).

use crate::command::{Command, Context, Outcome};
use crate::ui;

pub struct Time;

impl Command for Time {
    fn name(&self) -> &str {
        "tiempo"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["hora", "clima", "time", "weather"]
    }

    fn description(&self) -> &str {
        "Muestra la hora y el clima del reino"
    }

    fn usage(&self) -> &str {
        ""
    }

    fn execute(&self, ctx: &mut Context<'_>, _args: &[String]) -> Outcome {
        let clock = ctx.world.clock;
        let weather = ctx.world.weather;
        let kingdom = ctx.world.story.kingdom.clone();

        ui::highlight(&format!("El tiempo en el reino de {}", kingdom));
        ui::text(&format!("  Reloj: {}", clock));
        ui::text(&format!("  Hora del reino: {}", clock.period()));
        ui::text(&format!("  Clima: {}", weather));

        Outcome::Continue
    }
}
