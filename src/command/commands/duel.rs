//! PvP: atacar a otro aventurero presente en la misma sala.
//!
//! El combate va por **rondas**: cada golpe queda pendiente en la presencia
//! del rival y él lo aplica al empezar su siguiente turno. Mientras tenga
//! daño sin resolver no se le puede volver a golpear, así que la víctima
//! siempre dispone de un turno para responder, huir o rendirse. Si cae, el
//! vencedor recoge su inventario y su bolsa.

use crate::command::{Context, Outcome};
use crate::ui;
use crate::util::normalize;

/// Intenta atacar a un jugador. Devuelve `None` si no hay nadie con ese
/// nombre en la sala (entonces el comando busca criaturas).
pub(super) fn try_attack(ctx: &mut Context<'_>, query: &str) -> Option<Outcome> {
    let me = ctx.player.name.clone();
    // Fuera del portal no se participa en el PvP del reino compartido.
    if !ctx.world.social.online(&me) {
        return None;
    }
    let room = ctx.player.room.clone();
    let target = ctx.world.social.find_in_room(&room, query, &me)?;

    let before = ctx
        .world
        .social
        .presence(&target)
        .map(|p| p.effective_hp())?;
    if before <= 0 {
        ui::notice(&format!("{target} ya ha caído."));
        return Some(Outcome::Continue);
    }

    // Una tregua vale mientras el rival no se mueva ni vuelva a atacar.
    if let Some(surrendered) = ctx
        .world
        .social
        .presence(&target)
        .and_then(|p| p.surrendered_to.clone())
    {
        if normalize(&surrendered) == normalize(&me) {
            ui::notice(&format!(
                "{target} se rindió ante ti; no puedes rematarlo. La tregua se rompe si cambia de sala o vuelve a atacar."
            ));
            return Some(Outcome::Continue);
        }
    }

    // Rondas: entre golpe y golpe el rival tiene su turno. Sin esto, dos
    // ataques seguidos podrían rematarlo sin que llegara a jugar.
    if ctx
        .world
        .social
        .presence(&target)
        .is_some_and(|p| p.pending > 0)
    {
        ui::notice(&format!(
            "{target} aún no ha tenido su turno: no puedes golpear dos veces seguidas. Espera a que actúe."
        ));
        return Some(Outcome::Continue);
    }

    // Atacar rompe treguas y súplicas: no se negocia a golpes.
    if let Some(attacker) = ctx.world.social.presence_mut(&me) {
        attacker.surrendered_to = None;
    }
    ctx.world.social.drop_pleas(&me);
    ctx.world.social.drop_pleas(&target);

    let level = ctx
        .world
        .social
        .presence(&target)
        .map(|p| p.level)
        .unwrap_or(1);
    let damage = ctx.rng.range(2, 5) + ctx.player.strength();
    let after = (before - damage).max(0);

    let mut loot = Vec::new();
    let mut purse = 0;
    // Un golpe mortal deja al rival con un último aliento para rendirse;
    // solo se remata si ya estaba a 1 PS.
    let mut mercy = false;
    let mut round = 0;
    if let Some(victim) = ctx.world.social.presence_mut(&target) {
        round = victim.round + 1;
        victim.round = round;
        victim.attacker = Some(me.clone());
        if !victim.attackers.iter().any(|a| a.eq_ignore_ascii_case(&me)) {
            victim.attackers.push(me.clone());
        }
        if after == 0 && before > 1 {
            victim.pending = victim.hp - 1;
            mercy = true;
        } else if after == 0 {
            victim.pending = victim.hp;
            victim.slain_by = Some(me.clone());
            purse = victim.gold;
            victim.gold = 0;
            loot = std::mem::take(&mut victim.inventory);
        } else {
            victim.pending = victim.hp - after;
        }
    }

    ctx.world.social.say(
        &me,
        &room,
        &format!("¡{me} ataca a {target} por {damage} de daño! (asalto {round})"),
        None,
    );
    ctx.world.social.say(
        &me,
        &room,
        &format!("{me} te ataca por {damage} de daño (te quedan {after} PS, asalto {round})."),
        Some(target.clone()),
    );
    ui::notice(&format!(
        "¡Impactas a {target} con {damage} puntos de daño! (asalto {round})"
    ));

    if mercy {
        ctx.world.social.say(
            &me,
            &room,
            &format!(
                "Estás a un paso de la muerte (1 PS) a manos de {me}: «rendirse» te salva pagando un rescate."
            ),
            Some(target.clone()),
        );
        ui::notice(&format!(
            "{target} se sostiene con 1 PS. Si no se rinde ni huye, el próximo golpe lo remata."
        ));
        return Some(Outcome::Continue);
    }

    if after > 0 {
        ui::dim(&format!(
            "{target} queda herido ({after} PS). Podrá responder en su turno."
        ));
        return Some(Outcome::Continue);
    }

    // Sus ofertas pendientes también caen con él: los objetos van al
    // botín y el comprador se entera.
    let canceled = ctx.world.market.cancel_seller(&target);
    for offer in &canceled {
        ctx.world.social.say(
            "reino",
            "",
            &format!(
                "La oferta #{} de {target} se cancela: ha caído en combate.",
                offer.id
            ),
            Some(offer.buyer.clone()),
        );
    }
    loot.extend(canceled.into_iter().map(|offer| offer.item));

    let looted = loot.len();
    for item in loot {
        ctx.player.inventory.push(item);
    }
    ctx.player.add_gold(purse);
    ctx.player.kills += 1;
    ctx.world.social.record_duel(&me, &target);
    let xp = (level * 6).max(5);
    let levels = ctx.player.gain_xp(xp);
    ui::success(&format!(
        "¡{target} cae ante ti! +{xp} XP · +{purse} oro · {looted} objeto(s)."
    ));
    if levels > 0 {
        ui::success(&format!(
            "✦ Subes de nivel: ahora eres nivel {} (+4 PS, +1 fuerza).",
            ctx.player.level()
        ));
    }
    ctx.world.social.say(
        &me,
        &room,
        &format!("{target} ha caído ante {me} y pierde cuanto llevaba."),
        None,
    );
    Some(Outcome::Continue)
}

#[cfg(test)]
#[path = "duel_tests.rs"]
mod tests;
