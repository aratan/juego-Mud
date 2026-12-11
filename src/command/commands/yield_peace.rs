//! Comando: rendirse en PvP (pedir perdón) para que no te rematen.
//!
//! La rendición es una oferta: pagas un rescate a quien te está golpeando
//! y él decide con `perdonar` (cobra y hay tregua) o `rechazar` (no cobra
//! nada y puede seguir atacando). Mientras no responda, el daño ya
//! recibido no se cura: si estás a 1 PS, sigues a 1 PS.

use crate::command::{Command, Context, Outcome};
use crate::ui;

pub struct Yield;

impl Command for Yield {
    fn name(&self) -> &str {
        "rendirse"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["perdon", "rendir", "yield", "surrender"]
    }

    fn description(&self) -> &str {
        "Pide perdón en PvP: ofreces un rescate y tu agresor acepta o rechaza"
    }

    fn usage(&self) -> &str {
        "[jugador]"
    }

    fn execute(&self, ctx: &mut Context<'_>, args: &[String]) -> Outcome {
        let me = ctx.player.name.clone();
        let room = ctx.player.room.clone();

        if let Some(foe) = ctx
            .world
            .social
            .presence(&me)
            .and_then(|p| p.surrendered_to.clone())
        {
            ui::notice(&format!(
                "Ya te rendiste ante {foe}. La tregua dura hasta que cambies de sala o ataques."
            ));
            return Outcome::Continue;
        }

        let query = args.join(" ");
        let foe = if query.trim().is_empty() {
            ctx.world
                .social
                .presence(&me)
                .and_then(|p| p.attacker.clone())
        } else {
            ctx.world.social.find_in_room(&room, &query, &me)
        };

        let Some(foe) = foe.filter(|name| ctx.world.social.online(name)) else {
            ui::error("No hay nadie a quien rendirte: solo sirve cuando alguien te ha atacado en esta sala.");
            return Outcome::Continue;
        };
        if ctx
            .world
            .social
            .presence(&foe)
            .is_none_or(|p| p.room != room)
        {
            ui::error(&format!(
                "{foe} ya no está aquí; no hay combate del que retirarse."
            ));
            return Outcome::Continue;
        }

        if ctx
            .world
            .social
            .plea(&me)
            .is_some_and(|plea| plea.attacker.eq_ignore_ascii_case(&foe))
        {
            ui::notice(&format!(
                "Ya has pedido perdón a {foe}; espera su respuesta («perdonar {me}» o «rechazar {me}»)."
            ));
            return Outcome::Continue;
        }

        // Rescate ofrecido: una cuarta parte de la bolsa, mínimo 1 si hay oro.
        // No se cobra hasta que el agresor acepte.
        let gold = ctx.player.gold();
        let ransom = if gold > 0 { (gold / 4).max(1) } else { 0 };
        ctx.world.social.lodge_plea(&me, &foe, ransom);

        ctx.world.social.say(
            &me,
            &room,
            &format!("{me} pide perdón a {foe} y ofrece {ransom} de oro por su vida."),
            None,
        );
        ctx.world.social.say(
            &me,
            &room,
            &format!(
                "{me} se rinde ante ti y ofrece {ransom} de oro. Responde con «perdonar {me}» o «rechazar {me}»."
            ),
            Some(foe.clone()),
        );
        ui::notice(&format!(
            "Pides perdón a {foe} con {ransom} de oro. Si rechaza la rendición, no paga."
        ));
        Outcome::Continue
    }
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
        // Como si acabara de recibir el golpe que la dejó a 1 PS.
        if let Some(presence) = world.social.presence_mut("Begoña") {
            presence.pending = 0;
            presence.attacker = Some("Ana".into());
        }
        (world, victim)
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
    fn rendirse_ofrece_rescate_sin_cobrar_todavia() {
        let (mut world, mut begoña) = arena();
        run(&mut world, &mut begoña, &Yield, &[]);

        assert_eq!(begoña.gold(), 40, "no paga hasta que acepten");
        let ana = world.social.presence("Ana").expect("Ana sigue ahí");
        assert_eq!(ana.gold, 100, "el agresor aún no cobra");
        let plea = world.social.plea("Begoña").expect("hay petición");
        assert_eq!(plea.attacker, "Ana");
        assert_eq!(plea.ransom, 10);

        let victim = world.social.presence("Begoña").expect("sigue viva");
        assert!(
            victim.surrendered_to.is_none(),
            "la tregua no es automática"
        );
    }

    #[test]
    fn pedir_perdon_dos_veces_al_mismo_agresor_no_duplica() {
        let (mut world, mut begoña) = arena();
        run(&mut world, &mut begoña, &Yield, &[]);
        run(&mut world, &mut begoña, &Yield, &[]);
        assert_eq!(
            world.social.pleas_for("Ana").len(),
            1,
            "solo hay una petición"
        );
    }

    #[test]
    fn sin_agresor_no_hay_nada_que_rendir() {
        let (mut world, mut begoña) = arena();
        if let Some(presence) = world.social.presence_mut("Begoña") {
            presence.attacker = None;
        }
        run(&mut world, &mut begoña, &Yield, &[]);
        assert_eq!(begoña.gold(), 40);
        assert!(world.social.plea("Begoña").is_none());
        assert!(world
            .social
            .presence("Begoña")
            .expect("sigue ahí")
            .surrendered_to
            .is_none());
    }

    #[test]
    fn rendirse_a_quien_no_esta_en_la_sala_avisa() {
        let (mut world, mut begoña) = arena();
        run(&mut world, &mut begoña, &Yield, &["fantasma"]);
        assert_eq!(begoña.gold(), 40);
        assert!(world.social.plea("Begoña").is_none());
    }
}
