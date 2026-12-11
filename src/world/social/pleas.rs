//! Peticiones de rendición: el que va a caer pide perdón y el agresor
//! decide. Mientras no responda no hay rescate ni tregua; si rechaza, se
//! queda sin cobrar.

use std::collections::HashMap;

use crate::util::normalize;

/// Una rendición ofrecida: quién la pide, a quién y cuánto ofrece.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plea {
    pub victim: String,
    pub attacker: String,
    pub ransom: u32,
}

/// Rendiciones pendientes, una por víctima.
#[derive(Debug, Default)]
pub struct Pleas {
    pending: HashMap<String, Plea>,
}

impl Pleas {
    /// Anota la petición de `victim` a `attacker` (sustituye la anterior).
    pub fn lodge(&mut self, victim: &str, attacker: &str, ransom: u32) -> Plea {
        let plea = Plea {
            victim: victim.to_string(),
            attacker: attacker.to_string(),
            ransom,
        };
        self.pending.insert(normalize(victim), plea.clone());
        plea
    }

    pub fn get(&self, victim: &str) -> Option<&Plea> {
        self.pending.get(&normalize(victim))
    }

    pub fn take(&mut self, victim: &str) -> Option<Plea> {
        self.pending.remove(&normalize(victim))
    }

    /// Peticiones que esperan la respuesta de `attacker`, ordenadas.
    pub fn for_attacker(&self, attacker: &str) -> Vec<Plea> {
        let mut list: Vec<Plea> = self
            .pending
            .values()
            .filter(|p| p.attacker.eq_ignore_ascii_case(attacker))
            .cloned()
            .collect();
        list.sort_by(|a, b| a.victim.cmp(&b.victim));
        list
    }

    /// Olvida todo lo que implique a `name` (se va, cambia de sala o muere).
    pub fn remove_player(&mut self, name: &str) {
        self.pending.retain(|_, p| {
            !p.victim.eq_ignore_ascii_case(name) && !p.attacker.eq_ignore_ascii_case(name)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_victima_tiene_una_peticion_y_el_agresor_las_ve() {
        let mut pleas = Pleas::default();
        pleas.lodge("Begoña", "Ana", 10);
        pleas.lodge("Begoña", "Ana", 15);
        plea_eq(pleas.get("begona"), 15);
        pleas.lodge("Ciro", "Ana", 2);
        assert_eq!(pleas.for_attacker("ana").len(), 2);
        assert_eq!(pleas.for_attacker("Ana")[0].victim, "Begoña");
        assert!(pleas.for_attacker("Bob").is_empty());
    }

    fn plea_eq(plea: Option<&Plea>, ransom: u32) {
        assert_eq!(plea.expect("hay petición").ransom, ransom);
    }

    #[test]
    fn aceptar_o_rechazar_la_retira() {
        let mut pleas = Pleas::default();
        pleas.lodge("Begoña", "Ana", 10);
        assert_eq!(pleas.take("Begoña").expect("pendiente").attacker, "Ana");
        assert!(pleas.take("Begoña").is_none());
    }

    #[test]
    fn al_irse_uno_se_olvidan_sus_peticiones() {
        let mut pleas = Pleas::default();
        pleas.lodge("Begoña", "Ana", 10);
        pleas.lodge("Ciro", "Ana", 4);
        pleas.remove_player("ANA");
        assert!(pleas.get("Begoña").is_none());
        assert!(pleas.get("Ciro").is_none());
    }
}
