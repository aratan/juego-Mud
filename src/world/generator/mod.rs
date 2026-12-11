//! Generación procedural del mundo: mapa, salas, ítems, PNJ, enemigos
//! y la historia de cada partida.
//!
//! La misma semilla produce siempre el mismo mundo (`Rng::seeded`),
//! así que una partida se puede compartir indicando su semilla.

mod content;
mod story;
#[cfg(test)]
mod tests;

use std::collections::HashMap;

mod consumables;

use super::{Direction, Item, Mob, Room, World};
use crate::util::Rng;
use crate::world::Weather;

use content::{
    DESCRIPTIONS, ENEMY_FLAVORS, ENEMY_NAMES, GREETINGS, ITEMS, PERSONALITIES, PLACES, PNJ_NAMES,
};
use story::{capitalize, fill, generate_story};

/// Genera un mundo completo (salas, ítems, mobs e historia).
pub fn generate(rng: &mut Rng) -> World {
    let mut world = World::new();
    world.seed = rng.seed();
    world.weather = Weather::random(rng);

    let mut story = generate_story(rng);
    world.story = story.clone();

    // ── Mapa: paseo aleatorio sobre una rejilla ────────────────────────
    // Cada sala nueva nace de una ya existente, así el mapa queda
    // siempre conectado.
    const WIDTH: i32 = 5;
    const HEIGHT: i32 = 4;
    let target = rng.range(10, 15) as usize;

    let start_cell = (WIDTH / 2, HEIGHT / 2);
    let mut cells: Vec<(i32, i32)> = vec![start_cell];
    while cells.len() < target {
        let idx = (rng.next_u64() % cells.len() as u64) as usize;
        let (x, y) = cells[idx];
        let (dx, dy) = match rng.range(0, 3) {
            0 => (0, -1),
            1 => (0, 1),
            2 => (-1, 0),
            _ => (1, 0),
        };
        let next = (x + dx, y + dy);
        if next.0 < 0 || next.1 < 0 || next.0 >= WIDTH || next.1 >= HEIGHT {
            continue;
        }
        if !cells.contains(&next) {
            cells.push(next);
        }
    }

    let mut cell_to_id: HashMap<(i32, i32), String> = HashMap::new();
    for (i, &cell) in cells.iter().enumerate() {
        cell_to_id.insert(cell, format!("sala_{}", i));
    }

    // Nombres de sala sin repetir.
    let mut places: Vec<&str> = PLACES.to_vec();
    rng.shuffle(&mut places);

    let mut rooms: Vec<Room> = Vec::with_capacity(cells.len());
    for (i, &(x, y)) in cells.iter().enumerate() {
        let id = cell_to_id[&(x, y)].clone();
        let (name, description) = if i == 0 {
            (
                format!("Plaza de {}", story.kingdom),
                format!(
                    "El corazón de {}. Desde aquí parten los caminos del \
                     reino; todos parecen llevar a algún problema.",
                    story.kingdom
                ),
            )
        } else {
            let place = places[i - 1];
            (
                place.to_string(),
                rng.pick(&DESCRIPTIONS).replace("{lugar}", place),
            )
        };
        rooms.push(Room::new(&id, &name, &description).with_pos(x, y));
    }

    // Salidas bidireccionales entre celdas adyacentes.
    for (i, &(x, y)) in cells.iter().enumerate() {
        let neighbors = [
            ((x, y - 1), Direction::North),
            ((x, y + 1), Direction::South),
            ((x + 1, y), Direction::East),
            ((x - 1, y), Direction::West),
        ];
        for (cell, dir) in neighbors {
            if let Some(target_id) = cell_to_id.get(&cell) {
                rooms[i].exit(dir, target_id);
            }
        }
    }

    // Ítems repartidos por el mapa (la plaza de partida queda limpia).
    for (i, room) in rooms.iter_mut().enumerate() {
        if i == 0 || !rng.chance(55) {
            continue;
        }
        let (name, desc, value) = ITEMS[(rng.next_u64() % ITEMS.len() as u64) as usize];
        room.items.push(Item::new(name, desc, value));
    }

    // Consumibles con bonus real, repartidos por el reino.
    consumables::add(&mut rooms, rng);

    for room in rooms {
        world.add_room(room);
    }
    world.set_start(&cell_to_id[&start_cell]);

    // ── Historia: la sala del tesoro es la más lejana de la plaza ──────
    let (sx, sy) = start_cell;
    let mut far = 1;
    for i in 1..cells.len() {
        let dist_far = (cells[far].0 - sx).abs() + (cells[far].1 - sy).abs();
        let dist = (cells[i].0 - sx).abs() + (cells[i].1 - sy).abs();
        if dist > dist_far {
            far = i;
        }
    }
    let treasure_room = cell_to_id[&cells[far]].clone();
    story.treasure_room = treasure_room.clone();
    world.story.treasure_room = treasure_room.clone();

    // ── Portal al reino compartido: la esquina de abajo a la derecha ──
    // Se marca (y se renombra) una sala ya existente; se evita la del
    // tesoro para no mezclar el objetivo de la aventura con el portal.
    let portal_cell = cells
        .iter()
        .filter(|cell| cell_to_id.get(*cell) != Some(&treasure_room))
        .max_by_key(|cell| (cell.1, cell.0))
        .copied()
        .or_else(|| cells.iter().max_by_key(|cell| (cell.1, cell.0)).copied());
    if let Some(cell) = portal_cell {
        if let Some(id) = cell_to_id.get(&cell) {
            if let Some(room) = world.room_mut(id) {
                room.name = "Portal del Reino".to_string();
                room.description = format!(
                    "{} Un arco de piedra antigua vibra aquí: quien lo cruza se asoma al reino compartido con otros aventureros.",
                    room.description
                );
            }
            world.set_portal(id);
        }
    }

    if let Some(room) = world.room_mut(&treasure_room) {
        room.items.push(Item::new(
            &story.treasure,
            &format!(
                "{} Su brillo no logra disimular el acecho de su guardián.",
                story.treasure
            ),
            500,
        ));
    }

    // ── Guardián del tesoro ────────────────────────────────────────────
    world.add_mob(
        Mob::new(
            "guardian",
            &story.guardian,
            &format!(
                "La criatura que custodia {}. Ha vencido a muchos \
                 aventureros antes que a ti.",
                story.treasure
            ),
            &treasure_room,
        )
        .with_stats(rng.range(14, 22), rng.range(3, 5), rng.range(4, 6), true)
        .drops(Item::new(
            "colmillo del guardián",
            "Un trofeo arrancado. Cuesta creer que sobrevivió a esto.",
            100,
        )),
    );

    // ── PNJ amistosos (con personalidad para la IA) ────────────────────
    let mut pnj_names: Vec<&str> = PNJ_NAMES.to_vec();
    rng.shuffle(&mut pnj_names);
    let pnj_count = rng.range(3, 5) as usize;
    for (k, pnj_name) in pnj_names.iter().take(pnj_count).enumerate() {
        // El primer PNJ siempre vive en la plaza inicial: el jugador
        // puede hablar con él (y probar la IA) desde el primer momento.
        let room_id = if k == 0 {
            world.start().to_string()
        } else {
            let room_idx = 1 + (rng.next_u64() % (cells.len() - 1) as u64) as usize;
            cell_to_id[&cells[room_idx]].clone()
        };
        let personality = PERSONALITIES[(rng.next_u64() % PERSONALITIES.len() as u64) as usize];
        let greeting = fill(rng.pick(&GREETINGS), &story);
        let description = format!(
            "Un habitante del reino de {}. {}.",
            story.kingdom,
            capitalize(personality)
        );
        world.add_mob(
            Mob::new(&format!("pnj_{}", k), pnj_name, &description, &room_id)
                .personality(personality)
                .greeting(&greeting),
        );
    }

    // ── Criaturas hostiles ─────────────────────────────────────────────
    let mut enemy_names: Vec<&str> = ENEMY_NAMES.to_vec();
    rng.shuffle(&mut enemy_names);
    let enemy_count = rng.range(2, 4) as usize;
    for (k, enemy_name) in enemy_names.iter().take(enemy_count).enumerate() {
        let room_idx = 1 + (rng.next_u64() % (cells.len() - 1) as u64) as usize;
        let room_id = cell_to_id[&cells[room_idx]].clone();
        let (drop_name, drop_desc, drop_value) =
            ITEMS[(rng.next_u64() % ITEMS.len() as u64) as usize];
        let flavor = ENEMY_FLAVORS[(rng.next_u64() % ENEMY_FLAVORS.len() as u64) as usize];
        world.add_mob(
            Mob::new(
                &format!("enemigo_{}", k),
                enemy_name,
                &format!("{} y con hambre. Ataca sin previo aviso.", flavor),
                &room_id,
            )
            .with_stats(rng.range(8, 16), rng.range(2, 4), rng.range(2, 4), true)
            .pursuer()
            .drops(Item::new(drop_name, drop_desc, drop_value / 2 + 5)),
        );
    }

    world
}
