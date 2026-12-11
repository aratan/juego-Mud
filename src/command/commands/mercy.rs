//! Aceptar o rechazar la rendición de un aventurero.
//!
//! `perdonar <jugador>` cobra el rescate ofrecido, perdona el daño pendiente
//! y concede una tregua. `rechazar <jugador>` (en el comando del mercado)
//! rechaza la súplica: el agresor se queda sin rescate y puede rematar.

use crate::command::{Command, Context, Outcome};
use crate::ui;

pub struct Perdon;

/// Acepta la rendición de `victim` y cobra su rescate.
fn accept(ctx: &mut Context<'_>, victim: &str) -> Outcome {
    let me = ctx.player.name.clone();
    let room = ctx.player.room.clone();

    let Some(plea) = ctx.world.social.take_plea(victim) else {
        ui::error(&format!(
            "No hay ninguna rendición de «{victim}» pendiente."
        ));
        return Outcome::Continue;
    };
    if !plea.attacker.eq_ignore_ascii_case(&me) {
        ctx.world
            .social
            .lodge_plea(&plea.victim, &plea.attacker, plea.ransom);
        ui::error(&format!(
            "La rendición de {} la decide {}, no tú.",
            plea.victim, plea.attacker
        ));
        return Outcome::Continue;
    }

    let Some(victim_presence) = ctx.world.social.presence(&plea.victim) else {
        ui::error(&format!("{} ya no está en el reino.", plea.victim));
        return Outcome::Continue;
    };
    if victim_presence.room != room {
        ui::error(&format!(
            "{} ya no está aquí; la rendición se anula.",
            plea.victim
        ));
        return Outcome::Continue;
    }

    let paid = plea.ransom.min(victim_presence.gold);
    if let Some(presence) = ctx.world.social.presence_mut(&plea.victim) {
        presence.gold = presence.gold.saturating_sub(paid);
        presence.pending = 0;
        presence.attacker = None;
        presence.round = 0;
        presence.surrendered_to = Some(me.clone());
    }
    ctx.player.add_gold(paid);

    ctx.world.social.say(
        &me,
        &room,
        &format!(
            "{me} acepta la rendición de {}: {paid} de oro y tregua.",
            plea.victim
        ),
        None,
    );
    ctx.world.social.say(
        &me,
        &room,
        &format!("{me} acepta tu rendición: te perdona la vida y cobra {paid} de oro."),
        Some(plea.victim.clone()),
    );
    ui::success(&format!(
        "Perdonas a {}: cobras {paid} de oro y no puedes volver a atacarlo mientras la tregua dure.",
        plea.victim
    ));
    Outcome::Continue
}

impl Command for Perdon {
    fn name(&self) -> &str {
        "perdonar"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["indultar"]
    }

    fn description(&self) -> &str {
        "Acepta la rendición de un aventurero y cobra el rescate ofrecido"
    }

    fn usage(&self) -> &str {
        "[jugador]"
    }

    fn execute(&self, ctx: &mut Context<'_>, args: &[String]) -> Outcome {
        let me = ctx.player.name.clone();
        let query = args.join(" ");

        if !query.trim().is_empty() {
            return accept(ctx, &query);
        }

        let pending = ctx.world.social.pleas_for(&me);
        match pending.as_slice() {
            [] => {
                ui::error("No hay ninguna rendición esperando tu respuesta.");
                Outcome::Continue
            }
            [only] => {
                let victim = only.victim.clone();
                accept(ctx, &victim)
            }
            _ => {
                ui::error("Hay varias rendiciones esperando: usa «perdonar <jugador>».");
                Outcome::Continue
            }
        }
    }
}

/// Rechaza la rendición de `query`: sin rescate y sin tregua.
pub(super) fn reject(ctx: &mut Context<'_>, query: &str) -> Outcome {
    let me = ctx.player.name.clone();
    if query.trim().is_empty() {
        ui::error("Uso: rechazar <número> (oferta) o rechazar <jugador> (rendición).");
        return Outcome::Continue;
    }

    let Some(plea) = ctx.world.social.plea(query) else {
        ui::error(&format!("No hay ninguna rendición de «{query}» pendiente."));
        return Outcome::Continue;
    };
    if !plea.attacker.eq_ignore_ascii_case(&me) {
        ui::error(&format!(
            "La rendición de {} no la decides tú.",
            plea.victim
        ));
        return Outcome::Continue;
    }

    let victim = plea.victim.clone();
    ctx.world.social.take_plea(&victim);
    let room = ctx.player.room.clone();
    ctx.world.social.say(
        &me,
        &room,
        &format!("{me} rechaza la rendición de {victim}: no cobra rescate y la tregua no vale."),
        None,
    );
    ui::notice(&format!(
        "Rechazas la rendición de {victim}. No cobras nada; si sigue ahí, puedes rematarlo."
    ));
    Outcome::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Player;
    use crate::util::Rng;
    use crate::world::{Room, World};

    fn arena() -> (World, Player) {
        let mut world = World::new();
        world.add_room(Room::new("plaza", "Plaza", "El centro."));
        world.set_start("plaza");
        world.social.sync(&Player::new("Ana", "plaza"));
        let mut victim = Player::new("Begoña", "plaza");
        victim.set_gold(40);
        victim.set_hp(1);
        world.social.sync(&victim);
        if let Some(presence) = world.social.presence_mut("Begoña") {
            presence.pending = 0;
            presence.attacker = Some("Ana".into());
        }
        world.social.lodge_plea("Begoña", "Ana", 10);
        (world, Player::new("Ana", "plaza"))
    }

    fn run(world: &mut World, player: &mut Player, command: &dyn Command, args: &[&str]) {
        let mut rng = Rng::new();
        let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        let ctx = &mut Context {
            player,
            world,
            rng: &mut rng,
            ai: None,
        };
        crate::ui::capture(|| command.execute(ctx, &args));
    }

    #[test]
    fn perdonar_cobra_el_rescate_y_da_tregua() {
        let (mut world, mut ana) = arena();
        run(&mut world, &mut ana, &Perdon, &["begona"]);

        assert_eq!(ana.gold(), 110, "cobra el rescate ofrecido");
        let victim = world.social.presence("Begoña").expect("sigue viva");
        assert_eq!(victim.gold, 30, "la víctima paga");
        assert_eq!(victim.surrendered_to.as_deref(), Some("Ana"));
        assert_eq!(victim.pending, 0);
        assert!(world.social.plea("Begoña").is_none());
    }

    #[test]
    fn perdonar_sin_nombre_acepta_la_unica_pendiente() {
        let (mut world, mut ana) = arena();
        run(&mut world, &mut ana, &Perdon, &[]);
        assert_eq!(ana.gold(), 110);
        assert!(world.social.plea("Begoña").is_none());
    }

    #[test]
    fn rechazar_deja_al_agresor_sin_rescate() {
        let (mut world, mut ana) = arena();
        run(
            &mut world,
            &mut ana,
            &super::super::market::Reject,
            &["begona"],
        );

        assert_eq!(ana.gold(), 100, "sin rescate");
        let victim = world.social.presence("Begoña").expect("sigue viva");
        assert_eq!(victim.gold, 40, "no paga nada");
        assert!(victim.surrendered_to.is_none(), "sin tregua");
        assert!(world.social.plea("Begoña").is_none());
    }

    #[test]
    fn solo_el_agresor_decide() {
        let (mut world, mut _ana) = arena();
        let mut ciro = Player::new("Ciro", "plaza");
        run(&mut world, &mut ciro, &Perdon, &["begona"]);
        assert!(world.social.plea("Begoña").is_some(), "la petición sigue");
        assert_eq!(ciro.gold(), 100);
    }
}
