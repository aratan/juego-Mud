//! Contratos del juego: tipos compartidos entre módulos.
//!
//! Toda struct, enum, trait y firma pública que crucen módulos vive aquí.
//! Los módulos de implementación (world, player, command) re-exportan
//! estos tipos; este archivo es la fuente única de verdad.

use serde::{Deserialize, Serialize};

// ── Stats de combate ──────────────────────────────────────────────────

/// Stats de combate compartidos entre jugador y mobs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatStats {
    /// Puntos de vida actuales.
    pub hp: i32,
    /// Vida máxima.
    pub max_hp: i32,
    /// Fuerza de ataque (daño base).
    pub strength: i32,
}

impl CombatStats {
    pub fn new(hp: i32, strength: i32) -> Self {
        Self {
            hp,
            max_hp: hp,
            strength,
        }
    }

    /// Aplica daño, devuelve el daño realmente infligido.
    pub fn hurt(&mut self, damage: i32) -> i32 {
        let actual = damage.min(self.hp);
        self.hp = (self.hp - damage).max(0);
        actual
    }

    pub fn is_dead(&self) -> bool {
        self.hp <= 0
    }

    /// Cura hasta max_hp, devuelve la curación aplicada.
    pub fn heal(&mut self, amount: i32) -> i32 {
        let before = self.hp;
        self.hp = (self.hp + amount).min(self.max_hp);
        self.hp - before
    }
}

// ── Bonus de objetos ──────────────────────────────────────────────────

/// Efecto que aporta un objeto al recogerlo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemBonus {
    /// +N de vida máxima (y cura N).
    MaxHp(i32),
    /// Cura N de vida directamente.
    HealHp(i32),
    /// +N de fuerza permanente.
    Strength(i32),
    /// Daño a enemigos en la sala al usar (N).
    AoE(i32),
}

impl ItemBonus {
    /// Descripción legible para la UI.
    pub fn description(&self) -> String {
        match self {
            ItemBonus::MaxHp(n) => format!("+{} vida máx", n),
            ItemBonus::HealHp(n) => format!("cura {} vida", n),
            ItemBonus::Strength(n) => format!("+{} fuerza", n),
            ItemBonus::AoE(n) => format!("daño área {} a enemigos", n),
        }
    }
}

// ── Progresión ────────────────────────────────────────────────────────

/// Nivel y experiencia del aventurero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progression {
    pub level: u32,
    pub xp: u32,
}

impl Progression {
    pub fn new() -> Self {
        Self { level: 1, xp: 0 }
    }

    /// Experiencia que falta para el siguiente nivel: sube con el nivel.
    pub fn xp_to_next(&self) -> u32 {
        10 + self.level * 10
    }

    /// Suma experiencia y devuelve cuántos niveles se han subido.
    pub fn gain(&mut self, amount: u32) -> u32 {
        self.xp += amount;
        let mut levels = 0;
        while self.xp >= self.xp_to_next() {
            self.xp -= self.xp_to_next();
            self.level += 1;
            levels += 1;
        }
        levels
    }

    /// Texto para el panel de estado.
    pub fn label(&self) -> String {
        format!(
            "Nivel {} · {}/{} XP",
            self.level,
            self.xp,
            self.xp_to_next()
        )
    }
}

impl Default for Progression {
    fn default() -> Self {
        Self::new()
    }
}

// ── Final de partida ──────────────────────────────────────────────────

/// Cómo terminó la partida (el jugador que sale a propósito no tiene
/// epílogo: no terminó, la dejó).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    Death,
    Victory,
}

/// Estadísticas de la partida, para el epílogo.
#[derive(Debug, Clone)]
pub struct RunStats {
    pub name: String,
    /// Reino donde ocurrió la partida.
    pub kingdom: String,
    pub seed: u64,
    pub seconds: u64,
    pub turns: u32,
    pub rooms_visited: usize,
    pub rooms_total: usize,
    pub kills: u32,
    pub level: u32,
    pub xp: u32,
    pub xp_to_next: u32,
    pub gold: u32,
}
