//! Sistema de comandos: trait, registro, parser y despacho.

pub mod commands;
pub mod parser;

use std::fmt::Write as _;

use crate::ai::Client;
use crate::player::Player;
use crate::util::Rng;
use crate::world::{Direction, World};

pub use parser::parse;

/// Resultado de ejecutar un comando.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Seguir jugando.
    Continue,
    /// El jugador quiere salir del juego.
    Quit,
}

/// Estado compartido que recibe cada comando.
pub struct Context<'a> {
    pub player: &'a mut Player,
    pub world: &'a mut World,
    pub rng: &'a mut Rng,
    /// Cliente de IA (llama.cpp server u otro endpoint compatible).
    pub ai: Option<&'a Client>,
}

/// Un comando del juego. Cada comando vive en su propio archivo
/// dentro de `commands/` y se registra en `commands::all()`.
pub trait Command {
    /// Nombre canónico del comando.
    fn name(&self) -> &str;

    /// Sinónimos aceptados.
    fn aliases(&self) -> &'static [&'static str] {
        &[]
    }

    /// Breve descripción para la ayuda.
    fn description(&self) -> &str {
        ""
    }

    /// Sintaxis de uso, p. ej. "ir <dirección>".
    fn usage(&self) -> &str {
        ""
    }

    /// Ejecuta el comando con los argumentos ya parseados.
    fn execute(&self, ctx: &mut Context<'_>, args: &[String]) -> Outcome;
}

/// Busca un comando por nombre o alias.
pub fn find<'a>(commands: &'a [Box<dyn Command>], verb: &str) -> Option<&'a dyn Command> {
    commands.iter().find_map(|c| {
        let matches = c.name() == verb || c.aliases().contains(&verb);
        matches.then_some(c.as_ref())
    })
}

/// Despacha un comando ya parseado. Lo usan tanto la TUI como el
/// servidor TCP, para que ambos jueguen exactamente con las mismas
/// reglas. Acepta también direcciones sueltas («n», «sur»).
pub fn run(
    commands: &[Box<dyn Command>],
    ctx: &mut Context<'_>,
    verb: &str,
    args: &[String],
) -> Outcome {
    // La ayuda necesita el registro completo de comandos.
    if matches!(verb, "ayuda" | "help" | "?" | "h") {
        print_help(commands);
        return Outcome::Continue;
    }

    if let Some(cmd) = find(commands, verb) {
        return cmd.execute(ctx, args);
    }

    if let Some(dir) = Direction::from_str(verb) {
        // Atajo: «n» equivale a «ir norte».
        return commands::go::Go.execute(ctx, &[dir.to_string()]);
    }

    crate::ui::error(&format!(
        "Comando desconocido: «{}». Escribe «ayuda» para ver la lista.",
        verb
    ));
    Outcome::Continue
}

/// Imprime la ayuda listando todos los comandos registrados.
pub fn print_help(commands: &[Box<dyn Command>]) {
    crate::ui::highlight("Comandos disponibles:");
    let mut width = 0;
    for c in commands {
        let label = format!("{} {}", c.name(), c.usage());
        width = width.max(label.len());
    }
    for c in commands {
        let mut label = c.name().to_string();
        if !c.usage().is_empty() {
            let _ = write!(label, " {}", c.usage());
        }
        crate::ui::dim(&format!(
            "  {:<width$}  {}",
            label,
            c.description(),
            width = width
        ));
    }
}
