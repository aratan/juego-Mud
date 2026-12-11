//! Comando `vender` y utilidades compartidas por los tratos.
//!
//! Solo funcionan con jugadores presentes en la misma sala. El trato es
//! inmediato: el vendedor entrega y el comprador paga de su bolsa.

use crate::command::{Command, Context, Outcome};
use crate::ui;

/// Una oferta ya interpretada: qué objeto, a quién y por cuánto.
pub(super) struct Deal {
    pub(super) item: String,
    pub(super) partner: String,
    pub(super) price: Option<u32>,
}

/// Interpreta `<objeto> <sep> <persona> [por <precio>]`.
///
/// Se usa la última aparición del separador para no confundirlo con las
/// preposiciones del nombre del objeto («poción de vida»).
pub(super) fn parse(args: &[String], sep: &str) -> Option<Deal> {
    let (head, price) = match args.iter().position(|a| a == "por") {
        Some(i) => {
            let price = args.get(i + 1)?.parse::<u32>().ok()?;
            if i + 2 != args.len() {
                return None;
            }
            (&args[..i], Some(price))
        }
        None => (args, None),
    };

    let pos = head.iter().rposition(|a| a == sep)?;
    let item = head[..pos].join(" ");
    let partner = head[pos + 1..].join(" ");
    if item.is_empty() || partner.is_empty() {
        return None;
    }
    Some(Deal {
        item,
        partner,
        price,
    })
}

/// Resuelve el interlocutor y avisa si no está en la sala.
pub(super) fn partner(ctx: &Context<'_>, deal: &Deal) -> Option<String> {
    let me = ctx.player.name.clone();
    let room = ctx.player.room.clone();
    match ctx.world.social.find_in_room(&room, &deal.partner, &me) {
        Some(name) => Some(name),
        None => {
            ui::error(&format!(
                "No hay ningún aventurero «{}» en esta sala.",
                deal.partner
            ));
            None
        }
    }
}

pub struct Sell;

impl Command for Sell {
    fn name(&self) -> &str {
        "vender"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["vende", "sell"]
    }

    fn description(&self) -> &str {
        "Vende un objeto a otro aventurero por oro"
    }

    fn usage(&self) -> &str {
        "<objeto> a <jugador> [por <precio>]"
    }

    fn execute(&self, ctx: &mut Context<'_>, args: &[String]) -> Outcome {
        let Some(deal) = parse(args, "a") else {
            ui::error("Uso: vender <objeto> a <jugador> [por <precio>]");
            return Outcome::Continue;
        };
        let Some(target) = partner(ctx, &deal) else {
            return Outcome::Continue;
        };
        let Some(idx) = ctx.player.find_item(&deal.item) else {
            ui::error(&format!("No llevas «{}».", deal.item));
            return Outcome::Continue;
        };

        let item = ctx.player.inventory[idx].clone();
        let price = deal.price.unwrap_or(item.value);
        let buyer_gold = ctx
            .world
            .social
            .presence(&target)
            .map(|p| p.gold)
            .unwrap_or(0);
        if buyer_gold < price {
            ui::error(&format!(
                "{target} no tiene {price} de oro (lleva {buyer_gold})."
            ));
            return Outcome::Continue;
        }

        let me = ctx.player.name.clone();
        let room = ctx.player.room.clone();
        ctx.player.inventory.remove(idx);
        if let Some(buyer) = ctx.world.social.presence_mut(&target) {
            buyer.gold -= price;
            buyer.inventory.push(item.clone());
        }
        ctx.player.add_gold(price);
        ctx.world.social.say(
            &me,
            &room,
            &format!("{me} vende {} a {target} por {price} de oro.", item.name),
            None,
        );
        ctx.world.social.say(
            &me,
            &room,
            &format!("{me} te vende {} por {price} de oro.", item.name),
            Some(target.clone()),
        );
        ctx.world
            .social
            .record_trade(&me, &target, &item.name, price);
        ui::success(&format!(
            "Vendes {} a {target} por {price} de oro.",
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

    fn setup() -> (World, Player) {
        let mut world = World::new();
        world.add_room(Room::new("plaza", "Plaza", "El centro."));
        world.set_start("plaza");
        let mut seller = Player::new("Ana", "plaza");
        seller
            .inventory
            .push(Item::new("poción de vida", "Cura.", 25));
        world.social.sync(&seller);
        world.social.sync(&Player::new("Bob", "plaza"));
        (world, seller)
    }

    #[test]
    fn vender_transfiere_objeto_y_oro() {
        let (mut world, mut seller) = setup();
        let mut rng = Rng::new();
        let args: Vec<String> = ["poción de vida", "a", "bob", "por", "30"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        {
            let ctx = &mut Context {
                player: &mut seller,
                world: &mut world,
                rng: &mut rng,
                ai: None,
            };
            crate::ui::capture(|| Sell.execute(ctx, &args));
        }

        assert!(seller.inventory.is_empty());
        assert_eq!(seller.gold(), 130);
        let bob = world.social.presence("Bob").expect("Bob sigue ahí");
        assert_eq!(bob.gold, 70);
        assert_eq!(bob.inventory.len(), 1);
        assert_eq!(world.social.take_trades().len(), 1);
    }

    #[test]
    fn el_separador_no_se_confunde_con_el_nombre_del_objeto() {
        let args: Vec<String> = ["poción de vida", "de", "ana", "por", "12"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let deal = parse(&args, "de").expect("oferta válida");
        assert_eq!(deal.item, "poción de vida");
        assert_eq!(deal.partner, "ana");
        assert_eq!(deal.price, Some(12));
    }

    #[test]
    fn una_oferta_sin_interlocutor_no_es_valida() {
        let args: Vec<String> = ["poción", "a"].iter().map(|s| s.to_string()).collect();
        assert!(parse(&args, "a").is_none());
    }
}
