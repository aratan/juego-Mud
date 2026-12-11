//! Comando: publicar una oferta de venta pendiente.
//!
//! El objeto sale del inventario y queda en depósito hasta que el
//! comprador responde con `aceptar` o `rechazar`.

use crate::command::{Command, Context, Outcome};
use crate::ui;

use super::trade::{parse, partner};

pub struct MakeOffer;

impl Command for MakeOffer {
    fn name(&self) -> &str {
        "ofrecer"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["oferta", "proponer", "offer"]
    }

    fn description(&self) -> &str {
        "Ofrece un objeto a otro aventurero; él decide si acepta"
    }

    fn usage(&self) -> &str {
        "<objeto> a <jugador> [por <precio>]"
    }

    fn execute(&self, ctx: &mut Context<'_>, args: &[String]) -> Outcome {
        let Some(deal) = parse(args, "a") else {
            ui::error("Uso: ofrecer <objeto> a <jugador> [por <precio>]");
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
        let price = deal.price.unwrap_or(item.value);
        let id = ctx.world.market.offer(&me, &target, item.clone(), price);

        ctx.world.social.say(
            &me,
            &room,
            &format!("{me} ofrece {} a {target} por {price} de oro.", item.name),
            None,
        );
        ctx.world.social.say(
            &me,
            &room,
            &format!(
                "{me} te ofrece {} por {price} de oro (oferta #{id}). \
                 «aceptar {id}» o «rechazar {id}».",
                item.name
            ),
            Some(target.clone()),
        );
        ui::success(&format!(
            "Ofreces {} a {target} por {price} de oro (oferta #{id}). Queda en depósito hasta que responda.",
            item.name
        ));
        Outcome::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Player;
    use crate::util::Rng;
    use crate::world::{Item, Room, World};

    #[test]
    fn ofrecer_saca_el_objeto_del_inventario_y_lo_deja_en_deposito() {
        let mut world = World::new();
        world.add_room(Room::new("plaza", "Plaza", "El centro."));
        world.set_start("plaza");
        world.social.sync(&Player::new("Ana", "plaza"));
        world.social.sync(&Player::new("Bob", "plaza"));

        let mut ana = Player::new("Ana", "plaza");
        ana.inventory.push(Item::new("elixir", "Arde.", 60));
        let mut rng = Rng::new();
        let args: Vec<String> = ["elixir", "a", "bob", "por", "40"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        {
            let ctx = &mut Context {
                player: &mut ana,
                world: &mut world,
                rng: &mut rng,
                ai: None,
            };
            crate::ui::capture(|| MakeOffer.execute(ctx, &args));
        }

        assert!(ana.inventory.is_empty());
        let offers = world.market.for_buyer("Bob");
        assert_eq!(offers.len(), 1);
        assert_eq!(offers[0].price, 40);
        assert_eq!(offers[0].item.name, "elixir");
    }
}
