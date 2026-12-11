//! Consultas sobre los aventureros conectados.

use crate::util::normalize;

use super::{Presence, Social};

impl Social {
    pub fn online(&self, name: &str) -> bool {
        self.presence(name).is_some()
    }

    pub fn presence(&self, name: &str) -> Option<&Presence> {
        self.presences.get(&self.key(name)?)
    }

    pub fn presence_mut(&mut self, name: &str) -> Option<&mut Presence> {
        let key = self.key(name)?;
        self.presences.get_mut(&key)
    }

    /// Todos los conectados, ordenados por nombre (para el mapa).
    pub fn everyone(&self) -> Vec<Presence> {
        let mut list: Vec<Presence> = self.presences.values().cloned().collect();
        list.sort_by(|a, b| a.name.cmp(&b.name));
        list
    }

    /// Nombres conectados, ordenados para una lista estable.
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.presences.keys().cloned().collect();
        names.sort();
        names
    }

    /// Aventureros de una sala, sin contar al que pregunta.
    pub fn in_room(&self, room: &str, except: &str) -> Vec<Presence> {
        let mut list: Vec<Presence> = self
            .presences
            .values()
            .filter(|p| p.room == room && !p.name.eq_ignore_ascii_case(except))
            .cloned()
            .collect();
        list.sort_by(|a, b| a.name.cmp(&b.name));
        list
    }

    /// Busca a alguien presente en la sala por nombre parcial.
    pub fn find_in_room(&self, room: &str, query: &str, except: &str) -> Option<String> {
        let q = normalize(query);
        self.presences
            .values()
            .find(|p| {
                p.room == room
                    && !p.name.eq_ignore_ascii_case(except)
                    && normalize(&p.name).contains(&q)
            })
            .map(|p| p.name.clone())
    }
}
