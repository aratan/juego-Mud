//! Consumibles con bonus que el jugador aplica con «usar».
//!
//! Los efectos viven en `ItemBonus`; aquí solo se eligen nombres y se
//! reparten por salas. Sin ellos, el botín sería únicamente valor.

use crate::contracts::ItemBonus;
use crate::util::Rng;

use super::super::{Item, Room};

/// Poción de la plaza inicial y tres consumibles por el resto del reino.
pub(super) fn add(rooms: &mut [Room], rng: &mut Rng) {
    // La plaza queda limpia de botín, salvo esta poción: da margen de
    // error antes del primer combate y enseña el comando.
    rooms[0].items.push(Item::with_bonus(
        "poción de vida",
        "Un frasco tibio de hierbas del reino. Cura 12 puntos.",
        25,
        ItemBonus::HealHp(12),
    ));

    if rooms.len() < 2 {
        return;
    }
    const CONSUMABLES: [(&str, &str, u32, ItemBonus); 3] = [
        (
            "tónico de hierro",
            "Sabe a óxido, pero endurece el cuerpo.",
            45,
            ItemBonus::MaxHp(5),
        ),
        (
            "bomba de humo",
            "Pólvora, azufre y paciencia.",
            40,
            ItemBonus::AoE(6),
        ),
        (
            "elixir de furia",
            "Un trago y los nudillos arden.",
            60,
            ItemBonus::Strength(2),
        ),
    ];
    for (name, desc, value, bonus) in CONSUMABLES {
        let idx = 1 + (rng.next_u64() % (rooms.len() - 1) as u64) as usize;
        rooms[idx]
            .items
            .push(Item::with_bonus(name, desc, value, bonus));
    }
}
