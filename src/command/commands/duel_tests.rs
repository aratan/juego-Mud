//! Pruebas del PvP por rondas: cada golpe espera al turno del rival.

use super::*;
use crate::player::Player;
use crate::util::Rng;
use crate::world::{Item, Room, World};

fn arena() -> (World, Player) {
    let mut world = World::new();
    world.add_room(Room::new("plaza", "Plaza", "El centro."));
    world.set_start("plaza");
    world.social.sync(&Player::new("Ana", "plaza"));
    let mut victim = Player::new("Begoña", "plaza");
    victim.inventory.push(Item::new("elixir", "Arde.", 60));
    victim.set_gold(45);
    world.social.sync(&victim);
    (world, Player::new("Ana", "plaza"))
}

fn hit(ctx: &mut Context<'_>) -> Option<Outcome> {
    crate::ui::capture(|| try_attack(ctx, "begona")).0
}

/// La víctima actúa: aplica el daño pendiente y abre la siguiente ronda.
fn turno(world: &mut World) {
    let mut victim = Player::new("Begoña", "plaza");
    world.social.apply(&mut victim);
}

#[test]
fn el_golpe_queda_pendiente_hasta_el_turno_del_rival() {
    let (mut world, mut ana) = arena();
    let mut rng = Rng::new();
    let ctx = &mut Context {
        player: &mut ana,
        world: &mut world,
        rng: &mut rng,
        ai: None,
    };
    hit(ctx);

    let victim = ctx.world.social.presence("Begoña").expect("sigue ahí");
    assert!(victim.effective_hp() < 30, "el daño se ve al instante");
    assert!(victim.pending > 0, "pero aún no lo ha aplicado");
    assert_eq!(victim.attackers, vec!["Ana".to_string()]);
    assert_eq!(victim.round, 1, "primer asalto");
}

#[test]
fn no_se_puede_golpear_dos_veces_sin_que_el_rival_juegue() {
    let (mut world, mut ana) = arena();
    let mut rng = Rng::new();
    let hp;
    {
        let ctx = &mut Context {
            player: &mut ana,
            world: &mut world,
            rng: &mut rng,
            ai: None,
        };
        hit(ctx);
        hp = ctx
            .world
            .social
            .presence("Begoña")
            .map(|p| p.effective_hp())
            .unwrap_or(0);
    }
    {
        let ctx = &mut Context {
            player: &mut ana,
            world: &mut world,
            rng: &mut rng,
            ai: None,
        };
        let (_, lines) = crate::ui::capture(|| try_attack(ctx, "begona"));
        assert!(
            lines
                .iter()
                .any(|line| line.text.contains("aún no ha tenido su turno")),
            "el segundo golpe se rechaza: {lines:?}"
        );
        assert_eq!(ctx.world.social.presence("Begoña").unwrap().round, 1);
    }
    assert_eq!(
        world.social.presence("Begoña").unwrap().effective_hp(),
        hp,
        "sin daño nuevo"
    );

    turno(&mut world);
    {
        let ctx = &mut Context {
            player: &mut ana,
            world: &mut world,
            rng: &mut rng,
            ai: None,
        };
        hit(ctx);
    }
    let victim = world.social.presence("Begoña").expect("sigue ahí");
    assert_eq!(victim.round, 2, "segundo asalto tras el turno rival");
}

#[test]
fn el_golpe_mortal_deja_un_ultimo_aliento_para_rendirse() {
    let (mut world, mut ana) = arena();
    let mut rng = Rng::new();
    {
        let ctx = &mut Context {
            player: &mut ana,
            world: &mut world,
            rng: &mut rng,
            ai: None,
        };
        while ctx
            .world
            .social
            .presence("Begoña")
            .map(|p| p.effective_hp())
            .unwrap_or(0)
            > 1
        {
            hit(ctx);
            turno(ctx.world);
        }
    }

    let victim = world.social.presence("Begoña").expect("sigue viva");
    assert_eq!(victim.effective_hp(), 1, "no se remata de un golpe");
    assert!(victim.slain_by.is_none());
    assert_eq!(victim.attacker.as_deref(), Some("Ana"));

    {
        let ctx = &mut Context {
            player: &mut ana,
            world: &mut world,
            rng: &mut rng,
            ai: None,
        };
        hit(ctx);
    }
    let victim = world.social.presence("Begoña").expect("sigue ahí");
    assert_eq!(victim.effective_hp(), 0, "el segundo golpe sí remata");
    assert_eq!(victim.slain_by.as_deref(), Some("Ana"));
}

#[test]
fn matar_a_un_aventurero_da_botin_y_bolsa() {
    let (mut world, mut ana) = arena();
    let mut rng = Rng::new();
    {
        let ctx = &mut Context {
            player: &mut ana,
            world: &mut world,
            rng: &mut rng,
            ai: None,
        };
        for _ in 0..6 {
            hit(ctx);
            turno(ctx.world);
        }
    }

    assert!(ana.inventory.iter().any(|i| i.name == "elixir"));
    assert_eq!(ana.gold(), 145);
    assert_eq!(ana.kills, 1);
    let victim = world.social.presence("Begoña").expect("sigue ahí");
    assert_eq!(victim.effective_hp(), 0);
    assert_eq!(victim.gold, 0);
    assert!(victim.inventory.is_empty());
    assert_eq!(victim.slain_by.as_deref(), Some("Ana"));
}

#[test]
fn cambiar_de_sala_reinicia_el_combate() {
    let (mut world, mut ana) = arena();
    let mut rng = Rng::new();
    {
        let ctx = &mut Context {
            player: &mut ana,
            world: &mut world,
            rng: &mut rng,
            ai: None,
        };
        hit(ctx);
    }
    world.add_room(Room::new("bosque", "Bosque", "Árboles."));
    let mut victim = Player::new("Begoña", "bosque");
    world.social.apply(&mut victim);
    world.social.sync(&victim);
    assert_eq!(world.social.presence("Begoña").unwrap().round, 0);
}
