//! Reloj del mundo y clima: dan contexto a las conversaciones de la IA
//! y cambian con el paso del tiempo.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::util::Rng;

/// Estados de clima posibles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Weather {
    Despejado,
    Nublado,
    Lluvia,
    Tormenta,
    Niebla,
    Viento,
}

impl Weather {
    const ALL: [Weather; 6] = [
        Weather::Despejado,
        Weather::Nublado,
        Weather::Lluvia,
        Weather::Tormenta,
        Weather::Niebla,
        Weather::Viento,
    ];

    pub fn random(rng: &mut Rng) -> Self {
        Self::ALL[(rng.next_u64() % Self::ALL.len() as u64) as usize]
    }

    /// Probable transición temporal: a veces cambia, a veces no.
    pub fn advance(&mut self, rng: &mut Rng) {
        if !rng.chance(20) {
            return;
        }
        *self = match self {
            Weather::Despejado => {
                if rng.chance(60) {
                    Weather::Nublado
                } else {
                    Weather::Despejado
                }
            }
            Weather::Nublado => {
                if rng.chance(50) {
                    Weather::Lluvia
                } else if rng.chance(50) {
                    Weather::Despejado
                } else {
                    Weather::Viento
                }
            }
            Weather::Lluvia => {
                if rng.chance(40) {
                    Weather::Tormenta
                } else {
                    Weather::Nublado
                }
            }
            Weather::Tormenta => Weather::Lluvia,
            Weather::Niebla => {
                if rng.chance(50) {
                    Weather::Despejado
                } else {
                    Weather::Nublado
                }
            }
            Weather::Viento => {
                if rng.chance(50) {
                    Weather::Niebla
                } else {
                    Weather::Despejado
                }
            }
        };
    }
}

impl Weather {
    /// Cómo se ve el clima, para frases narrativas (p. ej. «ahora hay
    /// lluvia sin tregua»). Complementa al `Display` (que dice cómo
    /// «está»: lloviendo, tronando…).
    pub fn scenery(&self) -> &'static str {
        match self {
            Weather::Despejado => "cielo despejado",
            Weather::Nublado => "cielo cubierto",
            Weather::Lluvia => "lluvia sin tregua",
            Weather::Tormenta => "tormenta constante",
            Weather::Niebla => "niebla espesa",
            Weather::Viento => "viento aúllante",
        }
    }
}

impl fmt::Display for Weather {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Weather::Despejado => "despejado",
            Weather::Nublado => "nublado",
            Weather::Lluvia => "lloviendo",
            Weather::Tormenta => "tronando",
            Weather::Niebla => "con niebla",
            Weather::Viento => "ventoso",
        };
        write!(f, "{}", name)
    }
}

/// Reloj del mundo en minutos desde la medianoche.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Clock {
    minutes: u32,
}

impl Clock {
    /// Reloj inicial a la hora `hour` (0-23).
    pub fn new(hour: u32) -> Self {
        Clock::from_minutes((hour % 24) * 60)
    }

    /// Reloj a partir de minutos desde la medianoche (al cargar partida).
    pub fn from_minutes(minutes: u32) -> Self {
        Clock {
            minutes: minutes % (24 * 60),
        }
    }

    /// Minutos transcurridos desde la medianoche.
    pub fn minutes(&self) -> u32 {
        self.minutes
    }

    pub fn advance(&mut self, minutes: u32) {
        self.minutes = (self.minutes + minutes) % (24 * 60);
    }

    pub fn hour(&self) -> u32 {
        self.minutes / 60
    }

    /// Franja del día en español, para dar sabor a los mensajes.
    pub fn period(&self) -> &'static str {
        match self.hour() {
            0..=4 => "madrugada",
            5..=8 => "amanecer",
            9..=15 => "pleno día",
            16..=19 => "tarde",
            _ => "noche",
        }
    }
}

impl fmt::Display for Clock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.minutes / 60, self.minutes % 60)
    }
}
