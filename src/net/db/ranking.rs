//! Bajas PvP en SQLite: registro de cada muerte y ranking por reino.

use rusqlite::params;

use super::{now, Db};

impl Db {
    /// Guarda una baja PvP con su hora.
    pub fn log_duel(&self, killer: &str, victim: &str) -> rusqlite::Result<()> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO pvp_kills (kingdom, killer, victim, at) VALUES (?1, ?2, ?3, ?4)",
            params![self.kingdom, killer, victim, now()],
        )?;
        Ok(())
    }

    /// Ranking histórico del servidor: nombre y bajas, de más a menos.
    /// Es global a propósito: cada partida genera un reino nuevo, y un
    /// ranking que se borrara al empezar otro mundo no sería un ranking.
    pub fn ranking(&self, limit: u32) -> rusqlite::Result<Vec<(String, u32)>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            // El nombre mostrado es el último con el que se le vio, no el
            // primero: si alguien cambia mayúsculas, manda lo reciente.
            "SELECT (SELECT killer FROM pvp_kills p
                     WHERE LOWER(p.killer) = LOWER(k.killer)
                     ORDER BY p.id DESC LIMIT 1) AS name,
                    COUNT(*) AS kills
             FROM pvp_kills k
             GROUP BY LOWER(k.killer)
             ORDER BY kills DESC, name ASC
             LIMIT ?1",
        )?;
        let rows = stmt
            .query_map(params![limit], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, u32>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guarda_y_ordena_las_bajas() {
        let path = std::env::temp_dir().join(format!("mud-rs-duelos-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        {
            let db = Db::open(&path, "Aldehir").expect("abrir");
            db.log_duel("Ana", "Bob").expect("baja");
            db.log_duel("ana", "Ciro").expect("baja");
            db.log_duel("Bob", "Ciro").expect("baja");
            // El ranking es histórico del servidor: otra partida suma.
            let other = Db::open(&path, "Otro").expect("abrir");
            other.log_duel("Ciro", "Ana").expect("baja");
        }

        let db = Db::open(&path, "Aldehir").expect("reabrir");
        assert_eq!(
            db.ranking(10).expect("ranking"),
            vec![
                ("ana".to_string(), 2),
                ("Bob".to_string(), 1),
                ("Ciro".to_string(), 1)
            ]
        );
        assert_eq!(db.ranking(1).expect("ranking").len(), 1);
        let _ = std::fs::remove_file(&path);
    }
}
