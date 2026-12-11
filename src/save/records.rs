//! Récords de partidas anteriores, agrupados por mundo (semilla + reino).
//!
//! Se guardan aparte de la partida (que se borra al morir o ganar) para
//! que el menú de arranque pueda comparar incursiones en el mismo reino y
//! recordar cuál fue la última. Un archivo ilegible no impide jugar.

use std::fs;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::contracts::RunStats;

/// Cuántos mundos se conservan como máximo (los mejores primero).
const WORLDS_KEPT: usize = 8;

/// Última partida terminada, para poder repetir ese mundo o retomarlo.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LastRun {
    pub kingdom: String,
    pub seed: u64,
    pub level: u32,
    pub kills: u32,
    pub rooms: usize,
    pub won: bool,
}

/// Mejores marcas acumuladas en un mismo mundo.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldRecord {
    pub kingdom: String,
    pub seed: u64,
    pub runs: u32,
    pub wins: u32,
    pub best_level: u32,
    pub best_kills: u32,
    pub best_rooms: usize,
}

/// Récords de todas las partidas.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Records {
    pub runs: u32,
    pub wins: u32,
    pub last: Option<LastRun>,
    /// Un registro por semilla, ordenado de mejor a peor.
    pub worlds: Vec<WorldRecord>,
}

impl Records {
    /// `true` si todavía no hay ninguna partida que mostrar.
    pub fn is_empty(&self) -> bool {
        self.runs == 0
    }

    /// Línea de la última partida: reino, semilla y cómo acabó.
    pub fn last_line(&self) -> Option<String> {
        let last = self.last.as_ref()?;
        Some(format!(
            "Última: {} {} · nivel {} · {} salas{}",
            last.kingdom,
            seed_label(last.seed),
            last.level,
            last.rooms,
            if last.won { " · victoria" } else { "" }
        ))
    }

    /// Línea de un mundo con sus mejores marcas y cuántas veces se jugó.
    pub fn world_line(record: &WorldRecord) -> String {
        format!(
            "{} {} · nivel {} · {} · {} salas · {}",
            record.kingdom,
            seed_label(record.seed),
            record.best_level,
            plural(record.best_kills, "baja", "bajas"),
            record.best_rooms,
            plural(record.runs, "partida", "partidas")
        )
    }

    /// Cuántas partidas y victorias se acumulan en total.
    pub fn tally(&self) -> String {
        format!(
            "{} · {}",
            plural(self.runs, "partida", "partidas"),
            plural(self.wins, "victoria", "victorias")
        )
    }

    /// Incorpora una partida recién terminada al mundo que le toca.
    pub fn merge(&mut self, stats: &RunStats, won: bool) {
        self.runs += 1;
        self.wins += u32::from(won);
        self.last = Some(LastRun {
            kingdom: stats.kingdom.clone(),
            seed: stats.seed,
            level: stats.level,
            kills: stats.kills,
            rooms: stats.rooms_visited,
            won,
        });

        match self.worlds.iter_mut().find(|w| w.seed == stats.seed) {
            Some(world) => {
                world.kingdom = stats.kingdom.clone();
                world.runs += 1;
                world.wins += u32::from(won);
                world.best_level = world.best_level.max(stats.level);
                world.best_kills = world.best_kills.max(stats.kills);
                world.best_rooms = world.best_rooms.max(stats.rooms_visited);
            }
            None => self.worlds.push(WorldRecord {
                kingdom: stats.kingdom.clone(),
                seed: stats.seed,
                runs: 1,
                wins: u32::from(won),
                best_level: stats.level,
                best_kills: stats.kills,
                best_rooms: stats.rooms_visited,
            }),
        }

        self.worlds.sort_by(|a, b| {
            b.wins
                .cmp(&a.wins)
                .then(b.best_level.cmp(&a.best_level))
                .then(b.best_rooms.cmp(&a.best_rooms))
                .then(a.seed.cmp(&b.seed))
        });
        self.worlds.truncate(WORLDS_KEPT);
    }
}

/// Semilla en hexadecimal, como se escribe en la crónica.
fn seed_label(seed: u64) -> String {
    format!("#{seed:x}")
}

/// Concuerda el número con su sustantivo (`1 partida`, `2 partidas`).
fn plural(n: u32, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

/// Ruta del archivo de récords. `MUD_RECORDS_FILE` la sobrescribe; si no,
/// vive junto al guardado para que ambos se muevan juntos.
pub fn path() -> PathBuf {
    if let Ok(custom) = std::env::var("MUD_RECORDS_FILE") {
        return PathBuf::from(custom);
    }
    super::path().with_file_name("records.json")
}

/// Lee los récords; si no existen o están rotos, devuelve los vacíos.
pub fn load() -> Records {
    let Ok(json) = fs::read(path()) else {
        return Records::default();
    };
    serde_json::from_slice(&json).unwrap_or_default()
}

/// Anota una partida terminada. Un fallo de escritura no interrumpe nada:
/// los récords son un extra, no parte de la partida.
pub fn record(stats: &RunStats, won: bool) {
    let mut records = load();
    records.merge(stats, won);
    let _ = write(&records);
}

/// Escritura atómica, igual que la del guardado.
fn write(records: &Records) -> io::Result<()> {
    let path = path();
    if let Some(dir) = path.parent() {
        if !dir.as_os_str().is_empty() {
            fs::create_dir_all(dir)?;
        }
    }
    let json = serde_json::to_vec_pretty(records).map_err(io::Error::other)?;
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, json)?;
    fs::rename(&tmp, &path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats(kingdom: &str, seed: u64, level: u32, kills: u32, rooms: usize) -> RunStats {
        RunStats {
            name: "Ana".to_string(),
            kingdom: kingdom.to_string(),
            seed,
            seconds: 60,
            turns: 10,
            rooms_visited: rooms,
            rooms_total: 15,
            kills,
            level,
            xp: 0,
            xp_to_next: 20,
            gold: 0,
        }
    }

    #[test]
    fn las_marcas_se_agrupan_por_mundo() {
        let mut records = Records::default();
        records.merge(&stats("Brumaria", 42, 3, 8, 5), false);
        records.merge(&stats("Brumaria", 42, 2, 12, 4), true);
        records.merge(&stats("Eldoria", 7, 5, 1, 6), false);

        assert_eq!(records.runs, 3);
        assert_eq!(records.wins, 1);
        assert_eq!(records.worlds.len(), 2);

        // Primero el mundo con victorias; luego, por nivel.
        assert_eq!(records.worlds[0].kingdom, "Brumaria");
        assert_eq!(records.worlds[0].wins, 1);
        let eldoria = records.worlds.iter().find(|w| w.seed == 7).expect("mundo");
        assert_eq!(eldoria.best_level, 5);

        let bruma = records.worlds.iter().find(|w| w.seed == 42).expect("mundo");
        assert_eq!(bruma.runs, 2);
        assert_eq!(bruma.wins, 1);
        assert_eq!(bruma.best_level, 3);
        assert_eq!(bruma.best_kills, 12);
        assert_eq!(bruma.best_rooms, 5);
    }

    #[test]
    fn la_ultima_partida_recuerda_reino_y_semilla() {
        let mut records = Records::default();
        records.merge(&stats("Brumaria", 0x2a, 2, 1, 4), true);

        let last = records.last.as_ref().expect("última partida");
        assert_eq!(last.kingdom, "Brumaria");
        assert_eq!(last.seed, 0x2a);
        assert!(last.won);
        assert_eq!(
            records.last_line().expect("línea"),
            "Última: Brumaria #2a · nivel 2 · 4 salas · victoria"
        );
        assert_eq!(records.tally(), "1 partida · 1 victoria");
    }

    #[test]
    fn un_archivo_viejo_sin_campos_nuevos_se_lee() {
        let records: Records =
            serde_json::from_str(r#"{"runs":4,"worlds":[]}"#).expect("récords antiguos");
        assert_eq!(records.runs, 4);
        assert!(records.last.is_none());
    }
}
