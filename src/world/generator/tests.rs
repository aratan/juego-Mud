//! Tests de la generación procedural.

use std::collections::HashSet;

use super::generate;
use crate::util::Rng;
use crate::world::Mob;

#[test]
fn mismo_mundo_con_la_misma_semilla() {
    let a = generate(&mut Rng::seeded(42));
    let b = generate(&mut Rng::seeded(42));
    assert_eq!(a.story.kingdom, b.story.kingdom);
    assert_eq!(a.rooms().len(), b.rooms().len());
    assert_eq!(a.story.treasure_room, b.story.treasure_room);
}

#[test]
fn semillas_distintas_generan_reinos_distintos() {
    // Con 8 reinos, dos semillas casi seguro no coinciden; si un
    // día falla, la lotería ya ocurrió (1/8 de probabilidad por par).
    let a = generate(&mut Rng::seeded(1));
    let b = generate(&mut Rng::seeded(9973));
    assert_ne!(a.story.kingdom, b.story.kingdom);
}

#[test]
fn el_tesoro_esta_en_su_sala_custodiado() {
    let world = generate(&mut Rng::seeded(7));
    let room = world
        .room(&world.story.treasure_room)
        .expect("la sala del tesoro debe existir");
    assert!(
        room.items.iter().any(|i| i.name == world.story.treasure),
        "el tesoro debe estar en su sala"
    );
    let guardian = world
        .mobs_in(&world.story.treasure_room)
        .into_iter()
        .find(|m| m.hostile)
        .expect("el tesoro debe tener un guardián hostil");
    assert_eq!(guardian.name, world.story.guardian);
}

#[test]
fn todo_el_mapa_es_alcanzable_desde_la_plaza() {
    let world = generate(&mut Rng::seeded(123));
    let start = world.start().to_string();

    // BFS por las salidas desde la sala inicial.
    let mut seen: HashSet<String> = HashSet::new();
    let mut queue = vec![start.clone()];
    while let Some(id) = queue.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        if let Some(room) = world.room(&id) {
            queue.extend(room.exits.values().cloned());
        }
    }

    for (id, _) in world.rooms() {
        assert!(seen.contains(&id), "la sala {} es inalcanzable", id);
    }
}

#[test]
fn el_portal_esta_en_la_esquina_de_abajo_a_la_derecha() {
    let world = generate(&mut Rng::seeded(123));
    let portal = world.portal();
    assert!(!portal.is_empty(), "el mundo debe tener un portal");
    let room = world.room(portal).expect("la sala del portal existe");
    assert_eq!(room.name, "Portal del Reino");
    assert_ne!(portal, world.story.treasure_room, "no pisa el tesoro");

    let pos = room.pos.expect("el portal se dibuja en el mapa");
    for (id, other) in world.rooms() {
        if id == portal || id == world.story.treasure_room {
            continue;
        }
        if let Some(p) = other.pos {
            assert!(
                (pos.1, pos.0) >= (p.1, p.0),
                "{} queda más abajo o a la derecha que el portal",
                other.name
            );
        }
    }
}

#[test]
fn hay_pnj_con_personalidad_y_hostiles() {
    let world = generate(&mut Rng::seeded(2024));
    let mobs: Vec<Mob> = world
        .rooms()
        .iter()
        .flat_map(|(id, _)| world.mobs_in(id))
        .collect();
    assert!(
        mobs.iter().any(|m| !m.hostile && !m.personality.is_empty()),
        "deben existir PNJ amistosos con personalidad"
    );
    assert!(
        mobs.iter().any(|m| m.hostile),
        "deben existir criaturas hostiles"
    );
}

#[test]
fn la_plaza_inicial_siempre_tiene_un_pnj_amistoso() {
    for seed in 0..200u64 {
        let mut rng = Rng::seeded(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
        let world = generate(&mut rng);
        let amigos = world
            .mobs_in(world.start())
            .iter()
            .filter(|m| !m.hostile)
            .count();
        assert_eq!(
            amigos, 1,
            "la semilla {} debe dejar un PNJ amistoso en la plaza",
            seed
        );
    }
}
