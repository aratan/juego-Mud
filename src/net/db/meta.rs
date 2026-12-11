//! Metadatos persistentes del servidor.
//!
//! De momento solo la semilla del mundo: el modo servidor sin TUI la
//! guarda en SQLite para que al reiniciar el reino sea exactamente el
//! mismo (y los perfiles sigan apuntando a salas que existen).

use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};

use crate::util::Rng;

/// Clave de la semilla en la tabla `meta`.
const SEED_KEY: &str = "world_seed";

/// Semilla guardada, si el servidor ya arrancó alguna vez.
pub fn load_world_seed(path: &Path) -> rusqlite::Result<Option<u64>> {
    let conn = connect(path)?;
    let raw: Option<String> = conn
        .query_row(
            "SELECT value FROM meta WHERE key = ?1",
            params![SEED_KEY],
            |row| row.get(0),
        )
        .optional()?;
    Ok(raw.and_then(|value| value.parse().ok()))
}

/// Guarda (o actualiza) la semilla del mundo.
pub fn save_world_seed(path: &Path, seed: u64) -> rusqlite::Result<()> {
    let conn = connect(path)?;
    conn.execute(
        "INSERT INTO meta (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![SEED_KEY, seed.to_string()],
    )?;
    Ok(())
}

/// Semilla única del reino: la elegida, la ya guardada o una nueva.
///
/// La TUI y el servidor comparten este valor, así que el mapa y el mundo
/// son siempre los mismos. Si se elige una semilla explícita, pasa a ser
/// la del reino; si no, se adopta la que ya hubiera guardada.
pub fn realm_seed(path: &Path, chosen: Option<u64>) -> u64 {
    if let Some(seed) = chosen {
        persist(path, seed);
        return seed;
    }

    match load_world_seed(path) {
        Ok(Some(seed)) => return seed,
        Ok(None) => {}
        Err(e) => eprintln!("Aviso: no se pudo leer la semilla del reino: {e}"),
    }

    let seed = Rng::new().seed();
    persist(path, seed);
    seed
}

fn persist(path: &Path, seed: u64) {
    if let Err(e) = save_world_seed(path, seed) {
        eprintln!("Aviso: no se pudo guardar la semilla del reino: {e}");
    }
}

fn connect(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         CREATE TABLE IF NOT EXISTS meta (
             key   TEXT PRIMARY KEY,
             value TEXT NOT NULL
         );",
    )?;
    Ok(conn)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_db(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("mud-rs-meta-{}-{tag}.db", std::process::id()))
    }

    #[test]
    fn el_reino_adopta_la_semilla_guardada_si_no_se_elige_otra() {
        let path = temp_db("realm");
        let _ = std::fs::remove_file(&path);

        let primera = realm_seed(&path, None);
        assert_eq!(load_world_seed(&path).expect("leer"), Some(primera));
        assert_eq!(realm_seed(&path, None), primera);

        assert_eq!(realm_seed(&path, Some(0x2a)), 0x2a);
        assert_eq!(realm_seed(&path, None), 0x2a);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn la_semilla_sobrevive_a_reabrir_la_base() {
        let path = temp_db("seed");
        let _ = std::fs::remove_file(&path);
        assert_eq!(load_world_seed(&path).expect("leer"), None);

        save_world_seed(&path, 0x2a).expect("guardar");
        assert_eq!(load_world_seed(&path).expect("releer"), Some(0x2a));

        save_world_seed(&path, 99).expect("actualizar");
        assert_eq!(load_world_seed(&path).expect("releer"), Some(99));

        let _ = std::fs::remove_file(&path);
    }
}
