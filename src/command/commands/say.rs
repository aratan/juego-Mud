//! Comandos de chat: `decir` (sala actual) y `gritar` (todo el reino).
//!
//! Los mensajes se guardan en `World::social`; el servidor TCP los
//! difunde a los clientes y los guarda en SQLite.

use crate::command::{Command, Context, Outcome};
use crate::ui;

pub struct Say;

impl Command for Say {
    fn name(&self) -> &str {
        "decir"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["di", "say", "decir"]
    }

    fn description(&self) -> &str {
        "Habla a los aventureros de tu sala"
    }

    fn usage(&self) -> &str {
        "<mensaje>"
    }

    fn execute(&self, ctx: &mut Context<'_>, args: &[String]) -> Outcome {
        let text = args.join(" ");
        if text.trim().is_empty() {
            ui::error("¿Qué quieres decir? Uso: decir <mensaje>");
            return Outcome::Continue;
        }
        if !ctx.world.social.online(&ctx.player.name) {
            ui::dim("Estás fuera del reino compartido: entra en el Portal del Reino para hablar con otros aventureros.");
            return Outcome::Continue;
        }
        let name = ctx.player.name.clone();
        let room = ctx.player.room.clone();
        // `say` ya sanea: se muestra lo mismo que oirán los demás.
        let message = ctx.world.social.say(&name, &room, &text, None);
        ui::notice(&format!("Dices: «{}»", message.text));
        if ctx.world.social.in_room(&room, &name).is_empty() {
            ui::dim("(no hay otros aventureros en esta sala)");
        }
        Outcome::Continue
    }
}

pub struct Shout;

impl Command for Shout {
    fn name(&self) -> &str {
        "gritar"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["grito", "shout", "anunciar"]
    }

    fn description(&self) -> &str {
        "Grita un mensaje a todo el reino"
    }

    fn usage(&self) -> &str {
        "<mensaje>"
    }

    fn execute(&self, ctx: &mut Context<'_>, args: &[String]) -> Outcome {
        let text = args.join(" ");
        if text.trim().is_empty() {
            ui::error("¿Qué quieres gritar? Uso: gritar <mensaje>");
            return Outcome::Continue;
        }
        if !ctx.world.social.online(&ctx.player.name) {
            ui::dim("Estás fuera del reino compartido: entra en el Portal del Reino para gritar al reino.");
            return Outcome::Continue;
        }
        let name = ctx.player.name.clone();
        let message = ctx.world.social.say(&name, "", &text, None);
        ui::notice(&format!("Gritas al reino: «{}»", message.text));
        Outcome::Continue
    }
}
