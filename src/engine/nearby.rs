//! Avisos de movimiento en las salas contiguas dibujadas en el mapa.

use std::collections::HashMap;

use crate::ui;
use crate::world::lock;

use super::Game;

impl Game {
    /// Avisa cuando alguien entra en una sala contigua dibujada en el mapa.
    pub(super) fn announce_nearby(&mut self) {
        let (room, nearby, places) = {
            let world = lock(&self.world);
            let mut ids: Vec<String> = world
                .room(&self.player.room)
                .map(|r| r.exits.values().cloned().collect())
                .unwrap_or_default();
            ids.sort();
            ids.dedup();

            let mut nearby: Vec<(String, String)> = Vec::new();
            let mut places: HashMap<String, String> = HashMap::new();
            for id in ids {
                let Some(place) = world.room(&id) else {
                    continue;
                };
                // Solo las que el mapa dibuja: avisar de lo invisible sobra.
                if place.pos.is_none() {
                    continue;
                }
                places.insert(id.clone(), place.name.clone());
                for other in world.social.in_room(&id, &self.player.name) {
                    nearby.push((id.clone(), other.name));
                }
            }
            (self.player.room.clone(), nearby, places)
        };

        // Al cambiar de sala se toma la foto sin avisar de lo que ya había.
        if self.near_room != room {
            self.near_room = room;
            self.near = nearby;
            return;
        }

        for (id, name) in nearby_arrivals(&self.near, &nearby) {
            let place = places.get(&id).cloned().unwrap_or(id);
            ui::notice(&format!("◉ {name} entra en {place} (sala cercana)."));
        }
        self.near = nearby;
    }
}

/// Llegadas nuevas a las salas contiguas entre dos fotos.
fn nearby_arrivals(old: &[(String, String)], new: &[(String, String)]) -> Vec<(String, String)> {
    new.iter()
        .filter(|(room, name)| {
            !old.iter()
                .any(|(r, n)| r == room && n.eq_ignore_ascii_case(name))
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_avisa_de_las_llegadas_nuevas_alrededor() {
        let old = vec![("bosque".to_string(), "Ana".to_string())];
        let new = vec![
            ("bosque".to_string(), "Ana".to_string()),
            ("bosque".to_string(), "Zoe".to_string()),
        ];
        let arrivals = nearby_arrivals(&old, &new);
        assert_eq!(arrivals, vec![("bosque".to_string(), "Zoe".to_string())]);
        assert!(nearby_arrivals(&new, &new).is_empty());
    }
}
