//! El jugador: posición, inventario y stats.

use serde::{Deserialize, Serialize};

use crate::contracts::{CombatStats, Progression};
use crate::util::normalize;
use crate::world::{Item, QuestLog};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Player {
    pub name: String,
    pub room: String,
    pub inventory: Vec<Item>,
    /// Vida y fuerza: misma mecánica que cualquier otra criatura.
    stats: CombatStats,
    pub kills: u32,
    /// Bolsa de oro: se gana matando y se usa para comprar a otros.
    #[serde(default = "starting_gold")]
    gold: u32,
    /// Nivel y experiencia: el bucle de mejora de la partida.
    pub progression: Progression,
    /// Aventura principal y secundarias de esta partida.
    pub quests: QuestLog,
}

/// Oro con el que empieza un aventurero (también al cargar guardados
/// anteriores a la bolsa).
pub fn starting_gold() -> u32 {
    100
}

impl Player {
    pub fn new(name: &str, start_room: &str) -> Self {
        Player {
            name: name.to_string(),
            room: start_room.to_string(),
            inventory: Vec::new(),
            stats: CombatStats::new(30, 5),
            kills: 0,
            gold: starting_gold(),
            progression: Progression::new(),
            quests: QuestLog::default(),
        }
    }

    pub fn level(&self) -> u32 {
        self.progression.level
    }

    /// Suma experiencia y aplica la mejora de cada nivel: +4 de vida
    /// máxima (y curada) y +1 de fuerza. Devuelve los niveles subidos.
    pub fn gain_xp(&mut self, amount: u32) -> u32 {
        let levels = self.progression.gain(amount);
        for _ in 0..levels {
            self.stats.max_hp += 4;
            self.stats.hp += 4;
            self.stats.strength += 1;
        }
        levels
    }

    pub fn hp(&self) -> i32 {
        self.stats.hp
    }

    pub fn max_hp(&self) -> i32 {
        self.stats.max_hp
    }

    pub fn strength(&self) -> i32 {
        self.stats.strength
    }

    pub fn is_dead(&self) -> bool {
        self.stats.is_dead()
    }

    /// Aplica daño y devuelve el daño realmente recibido.
    pub fn hurt(&mut self, damage: i32) -> i32 {
        self.stats.hurt(damage)
    }

    /// Fija la vida actual (la usa el PvP al aplicar un golpe ajeno).
    pub fn set_hp(&mut self, hp: i32) {
        self.stats.hp = hp.clamp(0, self.stats.max_hp);
    }

    /// Cura hasta el máximo y devuelve la vida recuperada.
    pub fn heal(&mut self, amount: i32) -> i32 {
        self.stats.heal(amount)
    }

    /// Sube la vida máxima y cura lo mismo (tónico de hierro).
    pub fn add_max_hp(&mut self, amount: i32) {
        self.stats.max_hp += amount;
        self.stats.hp += amount;
    }

    pub fn add_strength(&mut self, amount: i32) {
        self.stats.strength += amount;
    }

    pub fn gold(&self) -> u32 {
        self.gold
    }

    pub fn add_gold(&mut self, amount: u32) {
        self.gold = self.gold.saturating_add(amount);
    }

    /// Intenta pagar; devuelve `false` si no hay oro suficiente.
    pub fn spend_gold(&mut self, amount: u32) -> bool {
        if self.gold < amount {
            return false;
        }
        self.gold -= amount;
        true
    }

    /// Fija el oro (el servidor lo sincroniza con la lista de conectados).
    pub fn set_gold(&mut self, gold: u32) {
        self.gold = gold;
    }

    /// Restaura un perfil guardado: nivel, bajas y bolsa.
    pub fn set_profile(&mut self, level: u32, kills: u32, gold: u32) {
        let level = level.max(1);
        self.progression.level = level;
        self.progression.xp = 0;
        self.kills = kills;
        self.gold = gold;
        self.stats.max_hp = 30 + 4 * (level as i32 - 1);
        self.stats.hp = self.stats.max_hp;
        self.stats.strength = 5 + (level as i32 - 1);
    }

    /// Busca un ítem del inventario por nombre parcial (sin distinguir
    /// mayúsculas ni tildes: «balsamo» encuentra «bálsamo»).
    pub fn find_item(&self, query: &str) -> Option<usize> {
        let q = normalize(query);
        self.inventory
            .iter()
            .position(|i| normalize(&i.name).contains(&q))
    }

    /// Valor total del oro/valor de los ítems transportados.
    pub fn carried_value(&self) -> u32 {
        self.inventory.iter().map(|i| i.value).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_curacion_no_pasa_del_maximo() {
        let mut p = Player::new("Ana", "sala_0");
        p.hurt(10);
        assert_eq!(p.hp(), 20);
        assert_eq!(p.heal(100), 10);
        assert_eq!(p.hp(), 30);
    }

    #[test]
    fn el_bonus_de_vida_sube_maximo_y_actual() {
        let mut p = Player::new("Ana", "sala_0");
        p.hurt(10);
        p.add_max_hp(5);
        assert_eq!(p.max_hp(), 35);
        assert_eq!(p.hp(), 25);
    }

    #[test]
    fn la_fuerza_es_acumulativa() {
        let mut p = Player::new("Ana", "sala_0");
        p.add_strength(2);
        assert_eq!(p.strength(), 7);
    }

    #[test]
    fn la_experiencia_sube_de_nivel_y_mejora_al_jugador() {
        let mut p = Player::new("Ana", "sala_0");
        assert_eq!(p.gain_xp(20), 1);
        assert_eq!(p.level(), 2);
        assert_eq!(p.progression.xp, 0);
        assert_eq!(p.max_hp(), 34);
        assert_eq!(p.hp(), 34);
        assert_eq!(p.strength(), 6);
    }

    #[test]
    fn encuentra_items_sin_tildes_ni_mayusculas() {
        let mut p = Player::new("Ana", "sala_0");
        p.inventory
            .push(Item::new("bálsamo de campaña", "Cura.", 35));
        assert_eq!(p.find_item("BALSAMO"), Some(0));
        assert_eq!(p.find_item("balsamo de campana"), Some(0));
        assert_eq!(p.find_item("elixir"), None);
    }

    #[test]
    fn el_oro_se_paga_solo_si_alcanza() {
        let mut p = Player::new("Ana", "sala_0");
        assert_eq!(p.gold(), starting_gold());
        assert!(p.spend_gold(starting_gold()));
        assert_eq!(p.gold(), 0);
        assert!(!p.spend_gold(1));
        p.add_gold(9);
        assert_eq!(p.gold(), 9);
    }

    #[test]
    fn el_perfil_restaura_nivel_vida_y_fuerza() {
        let mut p = Player::new("Ana", "sala_0");
        p.set_profile(3, 7, 250);
        assert_eq!(p.level(), 3);
        assert_eq!(p.max_hp(), 38);
        assert_eq!(p.strength(), 7);
        assert_eq!(p.kills, 7);
        assert_eq!(p.gold(), 250);
    }

    #[test]
    fn la_experiencia_se_acumula_entre_niveles() {
        let mut p = Player::new("Ana", "sala_0");
        assert_eq!(p.gain_xp(30), 1);
        // Nivel 2 pide 30 XP; quedan 10.
        assert_eq!(p.progression.xp, 10);
        assert_eq!(p.gain_xp(0), 0);
        assert_eq!(p.level(), 2);
    }
}
