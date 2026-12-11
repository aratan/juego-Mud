//! Comando: regalar un objeto a otro aventurero de la sala.

use crate::command::{Command, Context, Outcome};
use crate::ui;

use super::trade::{parse, partner};

pub struct Give;

impl Command for Give {
    fn name(&self) -> &str {
        "dar"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["entregar", "regalar", "give"]
    }

    fn description(&self) -> &str {
        "Entrega un objeto a otro aventurero de la sala"
    }

    fn usage(&self) -> &str {
        "<objeto> a <jugador>"
    }

    fn execute(&self, ctx: &mut Context<'_>, args: &[String]) -> Outcome {
        let Some(deal) = parse(args, "a") else {
            ui::error("Uso: dar <objeto> a <jugador>");
            return Outcome::Continue;
        };
        let Some(target) = partner(ctx, &deal) else {
            return Outcome::Continue;
        };
        let Some(idx) = ctx.player.find_item(&deal.item) else {
            ui::error(&format!("No llevas «{}».", deal.item));
            return Outcome::Continue;
        };

        let me = ctx.player.name.clone();
        let room = ctx.player.room.clone();
        let item = ctx.player.inventory.remove(idx);
        if let Some(presence) = ctx.world.social.presence_mut(&target) {
            presence.inventory.push(item.clone());
        }
        ctx.world.social.say(
            &me,
            &room,
            &format!("{me} entrega {} a {target}.", item.name),
            None,
        );
        ctx.world.social.say(
            &me,
            &room,
            &format!("{me} te entrega {}.", item.name),
            Some(target.clone()),
        );
        ui::success(&format!("Le das {} a {target}.", item.name));
        Outcome::Continue
    }
}
