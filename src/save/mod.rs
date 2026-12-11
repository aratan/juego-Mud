//! Guardado y carga de la partida en disco.
//!
//! No se serializa el mundo entero: se guarda la semilla y solo lo que
//! cambia al jugar (objetos en el suelo, criaturas, reloj, clima y
//! jugador). Al cargar se regenera el mundo desde la semilla —que es
//! determinista— y se aplica encima el estado guardado. Así el archivo
//! es pequeño y sobrevive a cambios en el generador.
//!
//! Las partidas antiguas se migran al vuelo: solo se rechazan las de una
//! versión futura (escritas por un juego más nuevo).

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::io;
use std::path::PathBuf;

pub mod records;

use serde::{Deserialize, Serialize};

use crate::player::Player;
use crate::util::Rng;
use crate::world::{generator, Clock, Item, Mob, Weather, World};

/// Versión del formato que se escribe.
pub const VERSION: u32 = 3;
/// Versión más antigua que se puede leer y migrar.
pub const MIN_VERSION: u32 = 1;

/// Instantánea de una partida.
#[derive(Debug, Serialize, Deserialize)]
pub struct SaveGame {
    pub version: u32,
    /// Semilla del mundo: con ella se regenera el mapa.
    pub seed: u64,
    pub player: Player,
    pub clock_minutes: u32,
    pub weather: Weather,
    /// Objetos que hay ahora en el suelo de cada sala.
    pub rooms: Vec<RoomItems>,
    /// Criaturas con su vida y su sala actuales.
    pub mobs: Vec<Mob>,
    /// Salas exploradas (la v2 la añadió; la v1 no la tenía).
    #[serde(default)]
    pub visited: Vec<String>,
    /// Comandos jugados (la v3 la añadió; antes volvían a cero al cargar).
    #[serde(default)]
    pub turns: u32,
}

/// Objetos del suelo de una sala.
#[derive(Debug, Serialize, Deserialize)]
pub struct RoomItems {
    pub id: String,
    pub items: Vec<Item>,
}

/// Error al guardar o cargar una partida.
#[derive(Debug)]
pub enum SaveError {
    Io(io::Error),
    Format(serde_json::Error),
    /// La escribió una versión del juego que este no sabe leer.
    Version(u32),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::Io(e) => write!(f, "no se pudo acceder al archivo: {e}"),
            SaveError::Format(e) => write!(f, "el archivo no es una partida válida: {e}"),
            SaveError::Version(v) => write!(
                f,
                "la partida es de la versión {v} y este juego lee de la {MIN_VERSION} a la {VERSION}"
            ),
        }
    }
}

impl std::error::Error for SaveError {}

impl From<io::Error> for SaveError {
    fn from(e: io::Error) -> Self {
        SaveError::Io(e)
    }
}

impl From<serde_json::Error> for SaveError {
    fn from(e: serde_json::Error) -> Self {
        SaveError::Format(e)
    }
}

/// Ruta del archivo de guardado. `MUD_SAVE_FILE` la sobrescribe.
pub fn path() -> PathBuf {
    if let Ok(custom) = std::env::var("MUD_SAVE_FILE") {
        return PathBuf::from(custom);
    }
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")));
    match base {
        Some(dir) => dir.join("mud-rs").join("partida.json"),
        None => PathBuf::from("partida.json"),
    }
}

/// `true` si hay una partida guardada (el menú la ofrece para continuar).
pub fn exists() -> bool {
    path().is_file()
}

/// Escribe la partida de forma atómica: primero el temporal y luego el
/// `rename`, para que un corte no deje el archivo a medias.
pub fn write(game: &SaveGame) -> Result<(), SaveError> {
    let path = path();
    if let Some(dir) = path.parent() {
        if !dir.as_os_str().is_empty() {
            fs::create_dir_all(dir)?;
        }
    }
    let json = serde_json::to_vec_pretty(game)?;
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, json)?;
    fs::rename(&tmp, &path)?;
    Ok(())
}

/// Lee la partida guardada, migra las versiones antiguas y comprueba que
/// no venga del futuro.
pub fn read() -> Result<SaveGame, SaveError> {
    let json = fs::read(path())?;
    let mut save: SaveGame = serde_json::from_slice(&json)?;
    if save.version < MIN_VERSION || save.version > VERSION {
        return Err(SaveError::Version(save.version));
    }
    migrate(&mut save);
    Ok(save)
}

/// Rellena los campos que las versiones anteriores no guardaban y marca
/// la partida con la versión actual.
fn migrate(save: &mut SaveGame) {
    if save.version < 2 {
        // La v1 no guardaba las salas visitadas: se conoce al menos la
        // actual, que es la que el jugador está viendo.
        save.visited = vec![save.player.room.clone()];
    }
    // La v3 añadió `turns`: en las anteriores vale 0 por `serde(default)`.
    save.version = VERSION;
}

/// Borra la partida (al morir o al ganar).
pub fn clear() {
    let _ = fs::remove_file(path());
}

/// Resumen de una línea para el menú de arranque.
pub fn summary(save: &SaveGame) -> String {
    format!(
        "Mundo #{:x} · {} · nivel {} · {:02}:{:02}",
        save.seed,
        save.player.name,
        save.player.level(),
        save.clock_minutes / 60,
        save.clock_minutes % 60
    )
}

impl SaveGame {
    /// Fotografía del estado actual del mundo y del jugador.
    pub fn capture(
        seed: u64,
        world: &World,
        player: &Player,
        visited: &HashSet<String>,
        turns: u32,
    ) -> Self {
        let mut explored: Vec<String> = visited.iter().cloned().collect();
        explored.sort();
        SaveGame {
            version: VERSION,
            seed,
            player: player.clone(),
            clock_minutes: world.clock.minutes(),
            weather: world.weather,
            rooms: world
                .rooms()
                .into_iter()
                .map(|(id, room)| RoomItems {
                    id,
                    items: room.items,
                })
                .collect(),
            mobs: world.mobs().to_vec(),
            visited: explored,
            turns,
        }
    }

    /// Regenera el mundo desde la semilla y le aplica el estado guardado.
    pub fn restore(&self) -> World {
        let mut world = generator::generate(&mut Rng::seeded(self.seed));
        world.set_clock(Clock::from_minutes(self.clock_minutes));
        world.set_weather(self.weather);
        world.set_mobs(self.mobs.clone());
        for saved in &self.rooms {
            if let Some(room) = world.room_mut(&saved.id) {
                room.items = saved.items.clone();
            }
        }
        world
    }
}

#[cfg(test)]
mod tests;
