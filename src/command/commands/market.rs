//! Comandos del mercado: ver ofertas pendientes, aceptarlas o rechazarlas.

use crate::command::{Command, Context, Outcome};
use crate::ui;
use crate::util::normalize;

pub struct Offers;

impl Command for Offers {
    fn name(&self) -> &str {
        "ofertas"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["mercado", "ofertas", "offers", "market"]
    }

    fn description(&self) -> &str {
        "Muestra las ofertas pendientes que has recibido y las que hiciste"
    }

    fn usage(&self) -> &str {
        ""
    }

    fn execute(&self, ctx: &mut Context<'_>, _args: &[String]) -> Outcome {
        let me = ctx.player.name.clone();
        let incoming = ctx.world.market.for_buyer(&me);
        let outgoing = ctx.world.market.by_seller(&me);

        if incoming.is_empty() && outgoing.is_empty() {
            ui::dim("No hay ofertas pendientes. Con «ofrecer <objeto> a <jugador> por <precio>» se publica una.");
            return Outcome::Continue;
        }
        if !incoming.is_empty() {
            ui::text("Ofertas que esperan tu respuesta:");
            for offer in &incoming {
                ui::text(&format!(
                    "  #{} {} ofrece {} por {} de oro · «aceptar {}» / «rechazar {}»",
                    offer.id, offer.seller, offer.item.name, offer.price, offer.id, offer.id
                ));
            }
        }
        if !outgoing.is_empty() {
            ui::text("Ofertas que has publicado:");
            for offer in &outgoing {
                ui::text(&format!(
                    "  #{} {} — {} por {} de oro (puedes retirarla con «rechazar {}»)",
                    offer.id, offer.buyer, offer.item.name, offer.price, offer.id
                ));
            }
        }
        Outcome::Continue
    }
}

pub struct Accept;

impl Command for Accept {
    fn name(&self) -> &str {
        "aceptar"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["acepta", "accept"]
    }

    fn description(&self) -> &str {
        "Acepta una oferta pendiente y paga su precio"
    }

    fn usage(&self) -> &str {
        "<número de oferta>"
    }

    fn execute(&self, ctx: &mut Context<'_>, args: &[String]) -> Outcome {
        let Some(id) = args.first().and_then(|a| a.parse::<u64>().ok()) else {
            ui::error("Uso: aceptar <número de oferta> (mira «ofertas»)");
            return Outcome::Continue;
        };
        let me = ctx.player.name.clone();
        let Some(offer) = ctx.world.market.find(id).cloned() else {
            ui::error(&format!("No existe la oferta #{id}."));
            return Outcome::Continue;
        };
        if normalize(&offer.buyer) != normalize(&me) {
            ui::error(&format!("La oferta #{id} no es para ti."));
            return Outcome::Continue;
        }
        if !ctx.world.social.online(&offer.seller) {
            ui::error(&format!(
                "{} ya no está conectado; la oferta #{id} se cancela.",
                offer.seller
            ));
            ctx.world.market.take(id);
            return Outcome::Continue;
        }
        if !ctx.player.spend_gold(offer.price) {
            ui::error(&format!(
                "Necesitas {} de oro y llevas {}.",
                offer.price,
                ctx.player.gold()
            ));
            return Outcome::Continue;
        }

        ctx.world.market.take(id);
        ctx.player.inventory.push(offer.item.clone());
        if let Some(seller) = ctx.world.social.presence_mut(&offer.seller) {
            seller.gold += offer.price;
        }
        let room = ctx.player.room.clone();
        ctx.world
            .social
            .record_trade(&offer.seller, &me, &offer.item.name, offer.price);
        ctx.world.social.say(
            &me,
            &room,
            &format!(
                "{me} acepta la oferta de {}: {} por {} de oro.",
                offer.seller, offer.item.name, offer.price
            ),
            None,
        );
        ctx.world.social.say(
            &me,
            &room,
            &format!(
                "{me} ha aceptado tu oferta de {} y te paga {} de oro.",
                offer.item.name, offer.price
            ),
            Some(offer.seller.clone()),
        );
        ui::success(&format!(
            "Aceptas la oferta: recibes {} y pagas {} de oro.",
            offer.item.name, offer.price
        ));
        Outcome::Continue
    }
}

pub struct Reject;

impl Command for Reject {
    fn name(&self) -> &str {
        "rechazar"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["rechaza", "cancelar", "reject"]
    }

    fn description(&self) -> &str {
        "Rechaza una oferta recibida o retira una que publicaste"
    }

    fn usage(&self) -> &str {
        "<número de oferta>"
    }

    fn execute(&self, ctx: &mut Context<'_>, args: &[String]) -> Outcome {
        // Con nombre en vez de número, rechaza una rendición pendiente.
        let Some(id) = args.first().and_then(|a| a.parse::<u64>().ok()) else {
            return super::mercy::reject(ctx, &args.join(" "));
        };
        let me = ctx.player.name.clone();
        let Some(offer) = ctx.world.market.find(id).cloned() else {
            ui::error(&format!("No existe la oferta #{id}."));
            return Outcome::Continue;
        };
        let buyer = normalize(&offer.buyer) == normalize(&me);
        let seller = normalize(&offer.seller) == normalize(&me);
        if !buyer && !seller {
            ui::error(&format!("La oferta #{id} no es tuya ni para ti."));
            return Outcome::Continue;
        }

        ctx.world.market.take(id);
        // El objeto vuelve al vendedor: a su jugador si es quien cancela,
        // o a su presencia para que lo recupere en su próximo turno.
        if seller {
            ctx.player.inventory.push(offer.item.clone());
        } else if let Some(presence) = ctx.world.social.presence_mut(&offer.seller) {
            presence.inventory.push(offer.item.clone());
        }

        let room = ctx.player.room.clone();
        ctx.world.social.say(
            &me,
            &room,
            &format!(
                "{me} {} la oferta de {} por {}.",
                if seller { "retira" } else { "rechaza" },
                offer.item.name,
                offer.price
            ),
            None,
        );
        ctx.world.social.say(
            &me,
            &room,
            &format!(
                "{me} ha {} tu oferta de {}; vuelve a tenerlo.",
                if seller { "retirado" } else { "rechazado" },
                offer.item.name
            ),
            Some(offer.seller.clone()),
        );
        ui::notice(&format!(
            "La oferta #{} se cancela; {} vuelve a {}.",
            id,
            offer.item.name,
            if seller { "tu inventario" } else { "su dueño" }
        ));
        Outcome::Continue
    }
}

#[cfg(test)]
mod tests;
