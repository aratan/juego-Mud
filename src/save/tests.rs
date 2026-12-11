//! Pruebas del guardado: ida y vuelta, reloj y migraciones.

use super::*;

fn sample() -> (SaveGame, World, Player) {
    let mut rng = Rng::seeded(99);
    let world = generator::generate(&mut rng);
    let mut player = Player::new("Ana", world.start());
    player.quests.start(&world);
    player.hurt(4);
    let visited: HashSet<String> = [player.room.clone(), "sala_3".to_string()]
        .into_iter()
        .collect();
    let save = SaveGame::capture(rng.seed(), &world, &player, &visited, 12);
    (save, world, player)
}

#[test]
fn la_partida_va_y_vuelve() {
    let (save, world, player) = sample();
    let json = serde_json::to_string(&save).expect("serializar");
    let back: SaveGame = serde_json::from_str(&json).expect("deserializar");

    assert_eq!(back.seed, save.seed);
    assert_eq!(back.player.hp(), player.hp());
    assert_eq!(back.player.room, player.room);
    assert_eq!(back.turns, 12);
    assert_eq!(
        back.visited,
        vec![player.room.clone(), "sala_3".to_string()]
    );

    let restored = back.restore();
    assert_eq!(restored.rooms().len(), world.rooms().len());
    assert_eq!(restored.story.treasure_room, world.story.treasure_room);
    assert_eq!(restored.mobs().len(), world.mobs().len());

    let treasure = restored
        .room(&restored.story.treasure_room)
        .expect("la sala del tesoro debe existir");
    assert!(treasure
        .items
        .iter()
        .any(|i| i.name == restored.story.treasure));
}

#[test]
fn el_reloj_y_las_bajas_se_conservan() {
    let (mut save, _world, _player) = sample();
    save.clock_minutes = 21 * 60 + 30;
    save.player.kills = 7;

    let back: SaveGame =
        serde_json::from_str(&serde_json::to_string(&save).unwrap()).expect("deserializar");
    let restored = back.restore();
    assert_eq!(restored.clock.minutes(), 21 * 60 + 30);
    assert_eq!(back.player.kills, 7);
}

#[test]
fn una_partida_v1_sin_salas_visitadas_se_migra() {
    let (save, _world, player) = sample();
    let mut value = serde_json::to_value(&save).expect("valor");
    let obj = value.as_object_mut().expect("objeto");
    obj.insert("version".into(), serde_json::json!(1));
    obj.remove("visited");

    let mut legacy: SaveGame = serde_json::from_value(value).expect("partida antigua");
    assert!(legacy.visited.is_empty(), "la v1 no tenía el campo");
    migrate(&mut legacy);
    assert_eq!(legacy.version, VERSION);
    assert_eq!(legacy.visited, vec![player.room]);
}

#[test]
fn una_partida_v2_sin_turnos_se_migra() {
    let (save, _world, _player) = sample();
    let mut value = serde_json::to_value(&save).expect("valor");
    let obj = value.as_object_mut().expect("objeto");
    obj.insert("version".into(), serde_json::json!(2));
    obj.remove("turns");

    let mut legacy: SaveGame = serde_json::from_value(value).expect("partida v2");
    assert_eq!(legacy.turns, 0, "la v2 no tenía el campo");
    migrate(&mut legacy);
    assert_eq!(legacy.version, VERSION);
}

#[test]
fn un_guardado_anterior_a_la_bolsa_recibe_el_oro_inicial() {
    let (save, _world, _player) = sample();
    let mut value = serde_json::to_value(&save).expect("valor");
    value
        .get_mut("player")
        .and_then(|p| p.as_object_mut())
        .expect("jugador")
        .remove("gold");

    let legacy: SaveGame = serde_json::from_value(value).expect("guardado sin bolsa");
    assert_eq!(legacy.player.gold(), crate::player::state::starting_gold());
}

#[test]
fn la_version_actual_no_se_toca() {
    let (mut save, _world, _player) = sample();
    save.visited = vec!["sala_1".to_string()];
    migrate(&mut save);
    assert_eq!(save.visited, vec!["sala_1".to_string()]);
}
