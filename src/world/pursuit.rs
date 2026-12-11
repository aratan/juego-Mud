//! Persecución: los hostiles marcados como perseguidores van detrás del
//! jugador sala a sala. Así el mundo abierto tiene presión: no basta con
//! huir una vez, hay que ganar distancia o plantar cara.

use crate::util::Rng;

use super::{Mob, World};

/// Probabilidad (0-100) de que un perseguidor dé el paso en cada acción
/// del jugador. Baja a propósito: da tiempo a leer y reaccionar.
const CHANCE: u32 = 45;

impl World {
    /// Mueve hacia `target` los hostiles que persiguen y están en una sala
    /// vecina. Devuelve los que acaban de entrar (para narrarlo).
    pub fn pursue(&mut self, target: &str, rng: &mut Rng) -> Vec<Mob> {
        let neighbours: Vec<String> = match self.room(target) {
            Some(room) => room.exits.values().cloned().collect(),
            None => return Vec::new(),
        };

        let mut arrivals = Vec::new();
        for mob in &mut self.mobs {
            if !mob.hostile || !mob.pursues || !mob.is_alive() || mob.room_id == target {
                continue;
            }
            if !neighbours.contains(&mob.room_id) || !rng.chance(CHANCE) {
                continue;
            }
            mob.room_id = target.to_string();
            arrivals.push(mob.clone());
        }
        arrivals
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Direction, Room};

    /// Dos salas conectadas: `norte` está al norte de `plaza`.
    fn mundo() -> World {
        let mut world = World::new();
        let mut plaza = Room::new("plaza", "Plaza", "El centro.");
        plaza.exit(Direction::North, "norte");
        let mut norte = Room::new("norte", "Bosque", "Árboles.");
        norte.exit(Direction::South, "plaza");
        world.add_room(plaza);
        world.add_room(norte);
        world.set_start("plaza");
        world
    }

    #[test]
    fn el_perseguidor_entra_en_la_sala_del_jugador() {
        let mut world = mundo();
        world.add_mob(
            Mob::new("gnoll", "gnoll", "Hambriento.", "norte")
                .with_stats(10, 2, 3, true)
                .pursuer(),
        );

        let mut rng = Rng::seeded(7);
        let mut arrivals = Vec::new();
        for _ in 0..100 {
            arrivals = world.pursue("plaza", &mut rng);
            if !arrivals.is_empty() {
                break;
            }
        }
        assert_eq!(arrivals.len(), 1);
        assert_eq!(arrivals[0].name, "gnoll");
        assert_eq!(world.mobs_in("plaza").len(), 1);
    }

    #[test]
    fn un_hostil_sin_persecucion_se_queda_quieto() {
        let mut world = mundo();
        world.add_mob(
            Mob::new("guardian", "guardián", "Vigila.", "norte").with_stats(20, 4, 5, true),
        );

        let mut rng = Rng::seeded(7);
        for _ in 0..100 {
            assert!(world.pursue("plaza", &mut rng).is_empty());
        }
        assert!(world.mobs_in("plaza").is_empty());
    }
}
