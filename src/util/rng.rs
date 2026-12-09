//! Generador pseudoaleatorio simple (xorshift64) para evitar
//! dependencias externas. Suficiente para dados de combate.

use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct Rng {
    /// Estado interno del xorshift.
    state: u64,
    /// Semilla original (para mostrarla al jugador: misma semilla,
    /// mismo mundo).
    seed: u64,
}

impl Rng {
    pub fn new() -> Self {
        Rng::seeded(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0x1234_5678_9ABC_DEF0),
        )
    }

    /// Crea un generador con semilla concreta: la misma semilla produce
    /// siempre el mismo mundo (clave para la generación procedural).
    pub fn seeded(seed: u64) -> Self {
        Rng {
            state: seed | 1, // nunca cero para xorshift
            seed,
        }
    }

    /// La semilla con la que se creó el generador.
    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        self.state
    }

    /// Entero en el rango [min, max] inclusivo.
    pub fn range(&mut self, min: i32, max: i32) -> i32 {
        if max <= min {
            return min;
        }
        let span = (max - min + 1) as u64;
        min + (self.next_u64() % span) as i32
    }

    /// Elige un elemento al azar de una lista.
    pub fn pick<'a>(&mut self, items: &'a [&'a str]) -> &'a str {
        if items.is_empty() {
            return "";
        }
        items[(self.next_u64() % items.len() as u64) as usize]
    }

    /// `true` con la probabilidad indicada (0-100).
    pub fn chance(&mut self, percent: u32) -> bool {
        (self.next_u64() % 100) < percent as u64
    }

    /// Baraja una lista in place (Fisher-Yates).
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = (self.next_u64() % (i as u64 + 1)) as usize;
            items.swap(i, j);
        }
    }
}

impl Default for Rng {
    fn default() -> Self {
        Rng::new()
    }
}
