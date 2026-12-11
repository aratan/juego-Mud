//! Comando: comprar un objeto a otro aventurero de la sala.

use crate::command::{Command, Context, Outcome};
use crate::ui;
use crate::util::normalize;

use super::trade::{parse, partner};

pub struct Buy;

impl Command for Buy {
    fn name(&self) -> &str {
        "comprar"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["compra", "buy"]
    }

    fn description(&self) -> &str {
        "Compra un objeto a otro aventurero presente en la sala"
    }

    fn usage(&self) -> &str {
        "<objeto> de <jugador> [por <precio>]"
    }

    fn execute(&self, ctx: &mut Context<'_>, args: &[String]) -> Outcome {
        let Some(deal) = parse(args, "de") else {
            ui::error("Uso: comprar <objeto> de <jugador> [por <precio>]");
            return Outcome::Continue;
        };
        let Some(seller) = partner(ctx, &deal) else {
            return Outcome::Continue;
        };

        let needle = normalize(&deal.item);
        let found = ctx.world.social.presence(&seller).and_then(|p| {
            p.inventory
                .iter()
                .position(|i| normalize(&i.name).contains(&needle))
                .map(|idx| (idx, p.inventory[idx].clone()))
        });
        let Some((idx, item)) = found else {
            ui::error(&format!("{seller} no vende «{}».", deal.item));
            return Outcome::Continue;
        };

        let price = deal.price.unwrap_or(item.value);
        if !ctx.player.spend_gold(price) {
            ui::error(&format!(
                "Necesitas {price} de oro y llevas {}.",
                ctx.player.gold()
            ));
            return Outcome::Continue;
        }

        let me = ctx.player.name.clone();
        let room = ctx.player.room.clone();
        if let Some(presence) = ctx.world.social.presence_mut(&seller) {
            presence.inventory.remove(idx);
            presence.gold += price;
        }
        ctx.player.inventory.push(item.clone());
        ctx.world.social.say(
            &me,
            &room,
            &format!("{me} compra {} a {seller} por {price} de oro.", item.name),
            None,
        );
        ctx.world.social.say(
            &me,
            &room,
            &format!("{me} te compra {} por {price} de oro.", item.name),
            Some(seller.clone()),
        );
        ctx.world
            .social
            .record_trade(&seller, &me, &item.name, price);
        ui::success(&format!("Compras {} por {price} de oro.", item.name));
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
    fn comprar_sin_oro_suficiente_no_cambia_nada() {
        let mut world = World::new();
        world.add_room(Room::new("plaza", "Plaza", "El centro."));
        world.set_start("plaza");
        let mut ana = Player::new("Ana", "plaza");
        ana.inventory.push(Item::new("poción de vida", "Cura.", 25));
        world.social.sync(&ana);
        world.social.sync(&Player::new("Bob", "plaza"));

        let mut buyer = Player::new("Bob", "plaza");
        buyer.set_gold(5);
        let mut rng = Rng::new();
        let args: Vec<String> = ["poción de vida", "de", "ana"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        {
            let ctx = &mut Context {
                player: &mut buyer,
                world: &mut world,
                rng: &mut rng,
                ai: None,
            };
            crate::ui::capture(|| Buy.execute(ctx, &args));
        }

        assert_eq!(buyer.gold(), 5);
        let seller = world.social.presence("Ana").expect("Ana sigue ahí");
        assert_eq!(seller.inventory.len(), 1);
        assert_eq!(world.social.take_trades().len(), 0);
    }

    #[test]
    fn comprar_transfiere_objeto_y_oro() {
        let mut world = World::new();
        world.add_room(Room::new("plaza", "Plaza", "El centro."));
        world.set_start("plaza");
        let mut ana = Player::new("Ana", "plaza");
        ana.inventory
            .push(Item::new("elixir de furia", "Arde.", 60));
        world.social.sync(&ana);
        world.social.sync(&Player::new("Bob", "plaza"));

        let mut buyer = Player::new("Bob", "plaza");
        let mut rng = Rng::new();
        let args: Vec<String> = ["elixir", "de", "ana", "por", "40"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        {
            let ctx = &mut Context {
                player: &mut buyer,
                world: &mut world,
                rng: &mut rng,
                ai: None,
            };
            crate::ui::capture(|| Buy.execute(ctx, &args));
        }

        assert_eq!(buyer.inventory.len(), 1);
        assert_eq!(buyer.gold(), 60);
        let seller = world.social.presence("Ana").expect("Ana sigue ahí");
        assert!(seller.inventory.is_empty());
        assert_eq!(seller.gold, 140);
        assert_eq!(world.social.take_trades().len(), 1);
    }
}
