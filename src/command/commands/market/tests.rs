//! Pruebas de los comandos del mercado.

use super::*;
use crate::player::Player;
use crate::util::Rng;
use crate::world::{Item, Room, World};

fn setup() -> (World, Player) {
    let mut world = World::new();
    world.add_room(Room::new("plaza", "Plaza", "El centro."));
    world.set_start("plaza");
    let mut ana = Player::new("Ana", "plaza");
    ana.inventory.push(Item::new("poción de vida", "Cura.", 25));
    world.social.sync(&ana);
    world.social.sync(&Player::new("Bob", "plaza"));
    let item = ana.inventory.remove(0);
    world.market.offer("Ana", "Bob", item, 40);
    (world, Player::new("Bob", "plaza"))
}

fn run(world: &mut World, player: &mut Player, command: &dyn Command, arg: &str) {
    let mut rng = Rng::new();
    let ctx = &mut Context {
        player,
        world,
        rng: &mut rng,
        ai: None,
    };
    crate::ui::capture(|| command.execute(ctx, &[arg.to_string()]));
}

#[test]
fn aceptar_paga_al_vendedor_y_entrega_el_objeto() {
    let (mut world, mut bob) = setup();
    run(&mut world, &mut bob, &Accept, "1");

    assert!(bob.inventory.iter().any(|i| i.name == "poción de vida"));
    assert_eq!(bob.gold(), 60);
    let seller = world.social.presence("Ana").expect("Ana sigue ahí");
    assert_eq!(seller.gold, 140);
    assert_eq!(world.social.take_trades().len(), 1);
    assert!(world.market.find(1).is_none());
}

#[test]
fn aceptar_sin_oro_no_consume_la_oferta() {
    let (mut world, mut bob) = setup();
    bob.set_gold(5);
    run(&mut world, &mut bob, &Accept, "1");

    assert_eq!(bob.gold(), 5);
    assert!(world.market.find(1).is_some());
    assert!(bob.inventory.is_empty());
}

#[test]
fn rechazar_devuelve_el_objeto_al_vendedor() {
    let (mut world, mut bob) = setup();
    run(&mut world, &mut bob, &Reject, "1");

    assert!(world.market.find(1).is_none());
    let seller = world.social.presence("Ana").expect("Ana sigue ahí");
    assert!(seller.inventory.iter().any(|i| i.name == "poción de vida"));
    assert_eq!(world.social.take_trades().len(), 0);
}

#[test]
fn solo_el_comprador_puede_aceptar() {
    let (mut world, _bob) = setup();
    let mut ciro = Player::new("Ciro", "plaza");
    run(&mut world, &mut ciro, &Accept, "1");

    assert!(world.market.find(1).is_some());
    assert!(ciro.inventory.is_empty());
}
