//! Pruebas del diario de misiones.

use super::*;
use crate::world::{Mob, Room};

fn mundo() -> World {
    let mut world = World::new();
    world.story.treasure = "la Llave".to_string();
    world.story.guardian = "Colmillosín".to_string();
    world.add_room(Room::new("sala_0", "Plaza", "El centro."));
    world.set_start("sala_0");
    world.add_mob(Mob::new("pnj_0", "Mira", "La guía.", "sala_0"));
    world.add_mob(
        Mob::new("guardian", "Colmillosín", "El guardián.", "sala_1").with_stats(20, 4, 5, true),
    );
    world
}

#[test]
fn la_principal_avanza_al_hablar_y_al_llevar_el_tesoro() {
    let world = mundo();
    let mut log = QuestLog::default();
    log.start(&world);
    assert!(log.main_objective().unwrap().contains("Mira"));

    log.note_talk("Mira");
    assert_eq!(log.update(&world, 0, &[]).len(), 0);
    assert_eq!(
        log.main_objective().unwrap(),
        "Derrota al guardián del tesoro"
    );

    let mut world = mundo();
    world.remove_mob("guardian");
    let tesoro = Item::new("la Llave", "Brilla.", 500);
    let done = log.update(&world, 0, std::slice::from_ref(&tesoro));
    assert!(done.iter().any(|c| c.title.contains("la Llave")));
    assert!(log.main_objective().is_none());
}

#[test]
fn la_recompensa_se_entrega_una_sola_vez() {
    let world = mundo();
    let mut log = QuestLog::default();
    log.start(&world);

    let done = log.update(&world, 3, &[]);
    assert_eq!(done.len(), 1);
    assert!(done[0].reward.is_some());
    assert!(log.update(&world, 3, &[]).is_empty());
}
