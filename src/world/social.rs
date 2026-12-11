//! Estado social del reino: quién está conectado, chat y tratos.
//!
//! Vive dentro de `World` para que el servidor TCP comparta una única
//! lista de aventureros. Aquí no hay E/S: los mensajes se acumulan y el
//! servidor los reparte (y los guarda en SQLite) después de cada turno.

mod pleas;
mod ranking;
mod roster;

use std::collections::HashMap;

pub use pleas::Plea;
use pleas::Pleas;
pub use ranking::DuelRecord;
use ranking::Ranking;

use super::Item;
use crate::player::Player;
use crate::util::{clean, normalize};

/// Cuántos mensajes de chat se conservan en memoria.
const MAX_CHAT: usize = 200;

/// Un aventurero conectado, tal y como lo ven los demás.
#[derive(Debug, Clone)]
pub struct Presence {
    pub name: String,
    pub room: String,
    pub hp: i32,
    pub max_hp: i32,
    pub level: u32,
    pub kills: u32,
    pub gold: u32,
    /// Espejo del inventario: permite regalar o vender entre sesiones.
    pub inventory: Vec<Item>,
    /// Daño recibido que el jugador aún no ha aplicado en su turno.
    pub pending: i32,
    /// Quién lo venció, si cayó en PvP.
    pub slain_by: Option<String>,
    /// Último aventurero que lo golpeó en esta sala.
    pub attacker: Option<String>,
    /// Quienes ya lo han golpeado alguna vez; sirve para reconocerlos.
    pub attackers: Vec<String>,
    /// Asalto del combate en curso (0 = sin combate en esta sala).
    pub round: u32,
    /// A quién se ha rendido: esa persona no puede volver a atacarlo
    /// mientras la tregua dure (hasta cambiar de sala o atacar).
    pub surrendered_to: Option<String>,
}

impl Presence {
    /// Vida que ven los demás: la última confirmada menos el daño pendiente.
    pub fn effective_hp(&self) -> i32 {
        (self.hp - self.pending).max(0)
    }
}

/// Un mensaje de chat. `to = Some(nombre)` lo hace privado.
#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub id: u64,
    /// Sala del autor; vacía = grito a todo el reino.
    pub room: String,
    pub author: String,
    pub text: String,
    pub to: Option<String>,
}

/// Un trato cerrado, para el registro persistente.
#[derive(Debug, Clone)]
pub struct TradeRecord {
    pub id: u64,
    pub seller: String,
    pub buyer: String,
    pub item: String,
    pub price: u32,
}

/// Presencias, historial de chat y tratos del reino.
#[derive(Debug, Default)]
pub struct Social {
    presences: HashMap<String, Presence>,
    chat: Vec<ChatMessage>,
    trades: Vec<TradeRecord>,
    next_chat: u64,
    next_trade: u64,
    /// Último mensaje ya repartido por el servidor (evita duplicados).
    published: u64,
    /// Último trato ya volcado a SQLite.
    published_trade: u64,
    /// Bajas PvP y sus conteos (en memoria + lo sembrado de SQLite).
    ranking: Ranking,
    /// Rendiciones esperando respuesta del agresor.
    pleas: Pleas,
}

impl Social {
    /// Refleja el estado del jugador en la lista de conectados. Respeta el
    /// daño pendiente de un ataque que aún no había visto.
    pub fn sync(&mut self, player: &Player) {
        let previous = self.presences.get(&player.name);
        let pending = previous.map(|p| p.pending).unwrap_or(0);
        let slain_by = previous.and_then(|p| p.slain_by.clone());
        // Cambiar de sala rompe el combate y la tregua: ya no hay nadie
        // al alcance a quien rendirse.
        let moved = previous.is_some_and(|p| p.room != player.room);
        if moved {
            self.pleas.remove_player(&player.name);
        }
        let attacker = previous.and_then(|p| p.attacker.clone()).filter(|_| !moved);
        let surrendered_to = previous
            .and_then(|p| p.surrendered_to.clone())
            .filter(|_| !moved);
        let attackers = previous.map(|p| p.attackers.clone()).unwrap_or_default();
        // Cambiar de sala reinicia el combate y su cuenta de asaltos.
        let round = previous.filter(|_| !moved).map(|p| p.round).unwrap_or(0);
        let presence = Presence {
            name: player.name.clone(),
            room: player.room.clone(),
            hp: player.hp(),
            max_hp: player.max_hp(),
            level: player.level(),
            kills: player.kills,
            gold: player.gold(),
            inventory: player.inventory.clone(),
            pending,
            slain_by,
            attacker,
            attackers,
            round,
            surrendered_to,
        };
        self.presences.insert(player.name.clone(), presence);
    }

    /// Trae solo lo material (inventario y oro), sin tocar la vida: sirve
    /// para que un pago o un regalo se vea al instante en la interfaz.
    pub fn apply_goods(&mut self, player: &mut Player) {
        let Some(key) = self.key(&player.name) else {
            return;
        };
        let Some(presence) = self.presences.get_mut(&key) else {
            return;
        };
        player.inventory = presence.inventory.clone();
        player.set_gold(presence.gold);
    }

    /// Trae al jugador lo que otros le hayan dado, cobrado o golpeado
    /// desde su último turno (inventario, oro y daño pendiente).
    pub fn apply(&mut self, player: &mut Player) {
        let Some(key) = self.key(&player.name) else {
            return;
        };
        let Some(presence) = self.presences.get_mut(&key) else {
            return;
        };
        let effective = presence.effective_hp();
        player.inventory = presence.inventory.clone();
        player.set_gold(presence.gold);
        player.set_hp(effective);
        // El golpe ya está aplicado: se confirma como vida actual.
        presence.hp = player.hp();
        presence.pending = 0;
    }

    pub fn leave(&mut self, name: &str) {
        self.pleas.remove_player(name);
        if let Some(key) = self.key(name) {
            self.presences.remove(&key);
        }
    }

    /// Anota una rendición pendiente de respuesta.
    pub fn lodge_plea(&mut self, victim: &str, attacker: &str, ransom: u32) {
        self.pleas.lodge(victim, attacker, ransom);
    }

    /// La rendición pendiente de `victim`, si la hay.
    pub fn plea(&self, victim: &str) -> Option<&Plea> {
        self.pleas.get(victim)
    }

    /// Rendiciones que esperan respuesta de `attacker`.
    pub fn pleas_for(&self, attacker: &str) -> Vec<Plea> {
        self.pleas.for_attacker(attacker)
    }

    /// Retira la rendición de `victim` (aceptada, rechazada o rota).
    pub fn take_plea(&mut self, victim: &str) -> Option<Plea> {
        self.pleas.take(victim)
    }

    /// Cualquier petición de `name`, como víctima o como agresor.
    pub fn drop_pleas(&mut self, name: &str) {
        self.pleas.remove_player(name);
    }

    /// Anota una baja PvP para el ranking y para SQLite.
    pub fn record_duel(&mut self, killer: &str, victim: &str) {
        self.ranking.record(killer, victim);
    }

    /// Bajas aún no guardadas en SQLite.
    pub fn take_duels(&mut self) -> Vec<DuelRecord> {
        self.ranking.take()
    }

    /// Carga los conteos que ya estaban en SQLite.
    pub fn seed_ranking(&mut self, rows: Vec<(String, u32)>) {
        self.ranking.seed(rows);
    }

    /// Ranking de bajas PvP, de más a menos.
    pub fn ranking(&self, limit: usize) -> Vec<(String, u32)> {
        self.ranking.top(limit)
    }

    /// Añade un mensaje al historial y devuelve su copia.
    pub fn say(&mut self, author: &str, room: &str, text: &str, to: Option<String>) -> ChatMessage {
        self.next_chat += 1;
        let message = ChatMessage {
            id: self.next_chat,
            room: room.to_string(),
            author: author.to_string(),
            // El chat viene de la red: sin escapes ni controles.
            text: clean(text, 240),
            to,
        };
        self.chat.push(message.clone());
        if self.chat.len() > MAX_CHAT {
            self.chat.remove(0);
        }
        message
    }

    /// Mensajes posteriores a `id`, en orden (consulta sin consumir).
    pub fn since(&self, id: u64) -> Vec<ChatMessage> {
        self.chat.iter().filter(|m| m.id > id).cloned().collect()
    }

    /// Retira los mensajes aún no repartidos. Solo una sesión recibe
    /// cada mensaje, así no se difunde ni se guarda dos veces.
    pub fn take_chat(&mut self) -> Vec<ChatMessage> {
        let fresh = self.since(self.published);
        if let Some(last) = fresh.last() {
            self.published = last.id;
        }
        fresh
    }

    /// Retira los tratos aún no volcados a SQLite.
    pub fn take_trades(&mut self) -> Vec<TradeRecord> {
        let fresh: Vec<TradeRecord> = self
            .trades
            .iter()
            .filter(|t| t.id > self.published_trade)
            .cloned()
            .collect();
        if let Some(last) = fresh.last() {
            self.published_trade = last.id;
        }
        fresh
    }

    /// Anota un trato cerrado entre dos aventureros.
    pub fn record_trade(&mut self, seller: &str, buyer: &str, item: &str, price: u32) {
        self.next_trade += 1;
        self.trades.push(TradeRecord {
            id: self.next_trade,
            seller: seller.to_string(),
            buyer: buyer.to_string(),
            item: item.to_string(),
            price,
        });
        if self.trades.len() > MAX_CHAT {
            self.trades.remove(0);
        }
    }

    /// Clave real de un nombre (admite mayúsculas y tildes distintas).
    fn key(&self, name: &str) -> Option<String> {
        let q = normalize(name);
        self.presences.keys().find(|k| normalize(k) == q).cloned()
    }
}

#[cfg(test)]
mod tests;
