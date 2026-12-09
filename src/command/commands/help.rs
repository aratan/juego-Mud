//! Comando: ayuda (generada dinámicamente desde el registro).

use crate::command::{print_help, Command, Context, Outcome};

pub struct Help;

impl Command for Help {
    fn name(&self) -> &str {
        "ayuda"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["help", "h", "?"]
    }

    fn description(&self) -> &str {
        "Muestra esta lista de comandos"
    }

    fn usage(&self) -> &str {
        ""
    }

    fn execute(&self, ctx: &mut Context<'_>, _args: &[String]) -> Outcome {
        // El registro completo vive en el engine; se pasa por args? No:
        // `help` se despacha especialmente desde el engine con el registro.
        // Este fallback solo se usa si alguien lo invoca sin registro.
        let _ = ctx;
        print_help(&[]);
        Outcome::Continue
    }
}
