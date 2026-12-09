//! Brasas ascendentes que decoran el splash.

use ratatui::style::Color;

use crate::util::Rng;

/// Número aleatorio en coma flotante dentro de `[lo, hi)`.
pub(super) fn frange(rng: &mut Rng, lo: f32, hi: f32) -> f32 {
    let t = (rng.next_u64() % 10_000) as f32 / 10_000.0;
    lo + (hi - lo) * t
}

pub(super) struct Ember {
    x: f32,
    y: f32,
    vy: f32,
    vx: f32,
    life: f32,
    max_life: f32,
}

impl Ember {
    pub(super) fn spawn(rng: &mut Rng, width: u16, height: u16) -> Self {
        Self {
            x: frange(rng, 2.0, width.saturating_sub(2).max(3) as f32),
            y: height.saturating_sub(2) as f32,
            vy: frange(rng, 0.25, 0.75),
            vx: frange(rng, -0.15, 0.15),
            life: 0.0,
            max_life: frange(rng, 15.0, 45.0),
        }
    }

    pub(super) fn x(&self) -> f32 {
        self.x
    }

    pub(super) fn y(&self) -> f32 {
        self.y
    }

    pub(super) fn set_y(&mut self, y: f32) {
        self.y = y;
    }

    pub(super) fn update(&mut self, rng: &mut Rng, width: u16, height: u16) {
        self.x += self.vx + (self.life * 0.2).sin() * 0.08;
        self.y -= self.vy;
        self.life += 1.0;

        if self.life >= self.max_life || self.y <= 1.0 {
            *self = Self::spawn(rng, width, height);
        }
    }

    pub(super) fn render_info(&self) -> (char, Color) {
        let ratio = self.life / self.max_life;
        if ratio < 0.2 {
            ('✦', Color::Rgb(255, 250, 200)) // Blanco incandescente
        } else if ratio < 0.5 {
            ('▲', Color::Rgb(255, 165, 0)) // Naranja fuego
        } else if ratio < 0.8 {
            ('•', Color::Rgb(200, 30, 30)) // Rojo brasa
        } else {
            ('·', Color::Rgb(90, 90, 100)) // Ceniza / humo
        }
    }
}
