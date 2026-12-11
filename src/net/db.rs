//! Persistencia social en SQLite.
//!
//! Guarda tres cosas que no caben en el guardado de una partida:
//! el perfil de cada aventurero (nivel, bajas y bolsa), el chat y los
//! tratos cerrados. Todo va etiquetado por reino, así que dos mundos
//! distintos no se mezclan en el mismo archivo.
//!
//! Si el archivo no se puede abrir, el servidor sigue funcionando sin
//! persistencia: `Db` es opcional para las sesiones.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

mod meta;
mod ranking;

pub use meta::{realm_seed, save_world_seed};

/// Archivo SQLite del reino (`MUD_DB_FILE`, por defecto `mud.db`).
pub fn path() -> PathBuf {
    PathBuf::from(std::env::var("MUD_DB_FILE").unwrap_or_else(|_| "mud.db".to_string()))
}

use rusqlite::{params, Connection, OptionalExtension};

use crate::world::social::{ChatMessage, TradeRecord};
use crate::world::Item;

/// Lo que sobrevive a una desconexión.
#[derive(Debug, Clone)]
pub struct Profile {
    pub level: u32,
    pub kills: u32,
    pub gold: u32,
    pub room: String,
    /// Lo que llevaba encima (también lo que volvió de una oferta).
    pub inventory: Vec<Item>,
}

/// Conexión compartida por todas las sesiones del servidor.
pub struct Db {
    conn: Mutex<Connection>,
    kingdom: String,
}

impl Db {
    /// Abre (o crea) la base de datos y su esquema.
    pub fn open(path: &Path, kingdom: &str) -> rusqlite::Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS profiles (
                 kingdom    TEXT NOT NULL,
                 name       TEXT NOT NULL,
                 level      INTEGER NOT NULL,
                 kills      INTEGER NOT NULL,
                 gold       INTEGER NOT NULL,
                 room       TEXT NOT NULL,
                 inventory  TEXT NOT NULL DEFAULT '[]',
                 updated_at INTEGER NOT NULL,
                 PRIMARY KEY (kingdom, name)
             );
             CREATE TABLE IF NOT EXISTS messages (
                 id         INTEGER PRIMARY KEY AUTOINCREMENT,
                 kingdom    TEXT NOT NULL,
                 room       TEXT NOT NULL,
                 author     TEXT NOT NULL,
                 text       TEXT NOT NULL,
                 private_to TEXT,
                 at         INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS trades (
                 id     INTEGER PRIMARY KEY AUTOINCREMENT,
                 kingdom TEXT NOT NULL,
                 seller TEXT NOT NULL,
                 buyer  TEXT NOT NULL,
                 item   TEXT NOT NULL,
                 price  INTEGER NOT NULL,
                 at     INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS pvp_kills (
                 id      INTEGER PRIMARY KEY AUTOINCREMENT,
                 kingdom TEXT NOT NULL,
                 killer  TEXT NOT NULL,
                 victim  TEXT NOT NULL,
                 at      INTEGER NOT NULL
             );",
        )?;
        ensure_inventory_column(&conn)?;
        Ok(Db {
            conn: Mutex::new(conn),
            kingdom: kingdom.to_string(),
        })
    }

    /// Perfil guardado de un aventurero, si ya jugó antes en este reino.
    pub fn profile(&self, name: &str) -> rusqlite::Result<Option<Profile>> {
        let conn = self.lock();
        conn.query_row(
            "SELECT level, kills, gold, room, inventory FROM profiles
             WHERE kingdom = ?1 AND name = ?2 COLLATE NOCASE",
            params![self.kingdom, name],
            |row| {
                let raw: String = row.get(4)?;
                Ok(Profile {
                    level: row.get(0)?,
                    kills: row.get(1)?,
                    gold: row.get(2)?,
                    room: row.get(3)?,
                    inventory: serde_json::from_str(&raw).unwrap_or_default(),
                })
            },
        )
        .optional()
    }

    /// Guarda (o actualiza) el perfil al desconectarse.
    pub fn save_stats(
        &self,
        name: &str,
        level: u32,
        kills: u32,
        gold: u32,
        room: &str,
        inventory: &[Item],
    ) -> rusqlite::Result<()> {
        let items = serde_json::to_string(inventory).unwrap_or_else(|_| "[]".to_string());
        let conn = self.lock();
        conn.execute(
            "INSERT INTO profiles (kingdom, name, level, kills, gold, room, inventory, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(kingdom, name) DO UPDATE SET
                 level = excluded.level,
                 kills = excluded.kills,
                 gold = excluded.gold,
                 room = excluded.room,
                 inventory = excluded.inventory,
                 updated_at = excluded.updated_at",
            params![self.kingdom, name, level, kills, gold, room, items, now()],
        )?;
        Ok(())
    }

    /// Copia un mensaje de chat al archivo.
    pub fn log_chat(&self, message: &ChatMessage) -> rusqlite::Result<()> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO messages (kingdom, room, author, text, private_to, at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                self.kingdom,
                message.room,
                message.author,
                message.text,
                message.to,
                now(),
            ],
        )?;
        Ok(())
    }

    /// Copia un trato al archivo.
    pub fn log_trade(&self, trade: &TradeRecord) -> rusqlite::Result<()> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO trades (kingdom, seller, buyer, item, price, at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                self.kingdom,
                trade.seller,
                trade.buyer,
                trade.item,
                trade.price,
                now(),
            ],
        )?;
        Ok(())
    }

    /// Últimos mensajes públicos de una sala, del más antiguo al más nuevo.
    pub fn recent_chat(&self, room: &str, limit: u32) -> rusqlite::Result<Vec<String>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT author, text FROM messages
             WHERE kingdom = ?1 AND room = ?2 AND private_to IS NULL
             ORDER BY id DESC LIMIT ?3",
        )?;
        let rows = stmt.query_map(params![self.kingdom, room, limit], |row| {
            let author: String = row.get(0)?;
            let text: String = row.get(1)?;
            Ok(format!("{author}: {text}"))
        })?;
        let mut lines = rows.collect::<rusqlite::Result<Vec<String>>>()?;
        lines.reverse();
        Ok(lines)
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Bases de datos anteriores al inventario: añade la columna si falta.
fn ensure_inventory_column(conn: &Connection) -> rusqlite::Result<()> {
    let mut stmt = conn.prepare("PRAGMA table_info(profiles)")?;
    let columns: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if !columns.iter().any(|c| c == "inventory") {
        conn.execute(
            "ALTER TABLE profiles ADD COLUMN inventory TEXT NOT NULL DEFAULT '[]'",
            [],
        )?;
    }
    Ok(())
}

/// Segundos desde la época, para ordenar y depurar.
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Player;

    #[test]
    fn perfiles_chat_y_tratos_sobreviven_a_reabrir() {
        let path = std::env::temp_dir().join(format!("mud-rs-test-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        {
            let db = Db::open(&path, "Aldehir").expect("abrir");
            let mut player = Player::new("Ana", "plaza");
            player.set_profile(2, 3, 77);
            player
                .inventory
                .push(Item::new("poción de vida", "Cura.", 25));
            db.save_stats(
                &player.name,
                player.level(),
                player.kills,
                player.gold(),
                &player.room,
                &player.inventory,
            )
            .expect("perfil");
            db.log_chat(&ChatMessage {
                id: 1,
                room: "plaza".into(),
                author: "Ana".into(),
                text: "hola".into(),
                to: None,
            })
            .expect("chat");
            db.log_trade(&TradeRecord {
                id: 1,
                seller: "Ana".into(),
                buyer: "Bob".into(),
                item: "poción".into(),
                price: 30,
            })
            .expect("trato");
        }

        let db = Db::open(&path, "Aldehir").expect("reabrir");
        let profile = db.profile("ana").expect("leer").expect("hay perfil");
        assert_eq!(profile.level, 2);
        assert_eq!(profile.kills, 3);
        assert_eq!(profile.gold, 77);
        assert_eq!(profile.room, "plaza");
        assert_eq!(profile.inventory.len(), 1);
        assert_eq!(profile.inventory[0].name, "poción de vida");
        assert_eq!(db.recent_chat("plaza", 5).expect("chat"), ["Ana: hola"]);
        assert!(db.profile("Bob").expect("leer").is_none());

        let _ = std::fs::remove_file(&path);
    }
}
