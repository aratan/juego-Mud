//! Ranking de bajas PvP del reino.
//!
//! Los conteos viven en memoria (para que el comando responda al instante,
//! también en la partida local) y cada baja se encola una sola vez para
//! que el servidor la guarde en SQLite. Al arrancar, el servidor siembra
//! los conteos con lo que había en el archivo.

use std::collections::HashMap;

use crate::util::normalize;

/// Una baja concreta, pendiente de guardar en SQLite.
#[derive(Debug, Clone)]
pub struct DuelRecord {
    pub id: u64,
    pub killer: String,
    pub victim: String,
}

/// Conteo de bajas por aventurero.
#[derive(Debug, Default)]
pub struct Ranking {
    /// Clave normalizada → (nombre tal y como se vio, bajas).
    counts: HashMap<String, (String, u32)>,
    duels: Vec<DuelRecord>,
    next: u64,
    published: u64,
}

impl Ranking {
    /// Anota una baja y devuelve el registro que espera a SQLite.
    pub fn record(&mut self, killer: &str, victim: &str) -> DuelRecord {
        let entry = self
            .counts
            .entry(normalize(killer))
            .or_insert_with(|| (killer.to_string(), 0));
        entry.0 = killer.to_string();
        entry.1 += 1;

        self.next += 1;
        let record = DuelRecord {
            id: self.next,
            killer: killer.to_string(),
            victim: victim.to_string(),
        };
        self.duels.push(record.clone());
        if self.duels.len() > 500 {
            self.duels.remove(0);
        }
        record
    }

    /// Bajas aún no guardadas en SQLite (solo se entregan una vez).
    pub fn take(&mut self) -> Vec<DuelRecord> {
        let fresh: Vec<DuelRecord> = self
            .duels
            .iter()
            .filter(|d| d.id > self.published)
            .cloned()
            .collect();
        if let Some(last) = fresh.last() {
            self.published = last.id;
        }
        fresh
    }

    /// Carga los conteos persistidos sin volver a encolarlos.
    pub fn seed(&mut self, rows: Vec<(String, u32)>) {
        for (name, kills) in rows {
            let entry = self
                .counts
                .entry(normalize(&name))
                .or_insert_with(|| (name.clone(), 0));
            entry.0 = name;
            entry.1 = entry.1.max(kills);
        }
    }

    /// Los `limit` primeros, de más a menos bajas (empate: por nombre).
    pub fn top(&self, limit: usize) -> Vec<(String, u32)> {
        let mut rows: Vec<(String, u32)> = self.counts.values().cloned().collect();
        rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        rows.truncate(limit);
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuenta_bajas_y_ordena_el_ranking() {
        let mut ranking = Ranking::default();
        ranking.record("Ana", "Bob");
        ranking.record("ana", "Ciro");
        ranking.record("Bob", "Ciro");

        let top = ranking.top(10);
        assert_eq!(top[0], ("ana".to_string(), 2));
        assert_eq!(top[1], ("Bob".to_string(), 1));
        assert_eq!(ranking.top(1).len(), 1);
    }

    #[test]
    fn cada_baja_se_entrega_una_sola_vez() {
        let mut ranking = Ranking::default();
        ranking.record("Ana", "Bob");
        assert_eq!(ranking.take().len(), 1);
        assert!(ranking.take().is_empty());
        ranking.record("Ana", "Ciro");
        assert_eq!(ranking.take().len(), 1);
    }

    #[test]
    fn sembrar_no_duplica_las_bajas_persistidas() {
        let mut ranking = Ranking::default();
        ranking.seed(vec![("Ana".into(), 3)]);
        assert_eq!(ranking.top(5), vec![("Ana".to_string(), 3)]);
        ranking.record("ana", "Bob");
        assert_eq!(ranking.top(5), vec![("ana".to_string(), 4)]);
        assert_eq!(ranking.take().len(), 1, "solo la nueva va a SQLite");
    }
}
