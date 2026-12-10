//! Contratos del juego: tipos compartidos entre módulos.
//!
//! Toda struct, enum, trait y firma pública que crucen módulos vive aquí.
//! Los módulos de implementación (world, player, command) re-exportan
//! estos tipos; este archivo es la fuente única de verdad.

// ── Stats de combate ──────────────────────────────────────────────────

/// Stats de combate compartidos entre jugador y mobs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
#[derive(Debug, Clone, PartialEq, Eq)]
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