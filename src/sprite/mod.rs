//! Sprites de píxeles (estilo Pico-8/NES) para la TUI y los clientes telnet.
//!
//! Cada sprite es una matriz diminuta que se dibuja con `▀`, usando el
//! color de arriba como frente y el de abajo como fondo: una celda de
//! terminal equivale a 1×2 píxeles. Se cargan imágenes de
//! `src/sprite/assets/` o `assets/sprites/` (se recortan y reducen); si no
//! existen, se usan los sprites procedurales de este módulo.

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
    widgets::Widget,
};
use std::sync::OnceLock;

use crate::world::World;

/// Un píxel RGBA.
pub type Rgba = [u8; 4];

mod art;
mod load;
pub mod telnet;

use art::{CHEST, LANDMARK, MONSTER, PALETTE, VILLAGER};

/// Instancia compartida entre la TUI y el servidor TCP.
static SHARED: OnceLock<SpriteSet> = OnceLock::new();

/// Un sprite: rejilla de píxeles RGBA.
pub struct Sprite {
    width: u16,
    height: u16,
    pixels: Vec<Rgba>,
}

impl Sprite {
    /// Construye un sprite a partir de arte ASCII y una paleta.
    /// `'.'` es transparente y cualquier carácter desconocido también.
    pub fn from_art(palette: &[(char, Rgba)], rows: &[&str]) -> Self {
        let width = rows.iter().map(|r| r.chars().count()).max().unwrap_or(0);
        let height = rows.len();
        let mut pixels = vec![[0, 0, 0, 0]; width * height];
        for (y, row) in rows.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                let color = palette
                    .iter()
                    .find(|(c, _)| *c == ch)
                    .map(|(_, rgba)| *rgba)
                    .unwrap_or([0, 0, 0, 0]);
                pixels[y * width + x] = color;
            }
        }
        Sprite {
            width: width as u16,
            height: height as u16,
            pixels,
        }
    }

    /// Construye el sprite a partir de píxeles RGBA ya preparados.
    pub(super) fn from_rgba(width: u16, height: u16, pixels: Vec<Rgba>) -> Self {
        Sprite {
            width,
            height,
            pixels,
        }
    }

    pub fn width(&self) -> u16 {
        self.width
    }

    /// Filas de terminal que ocupa (2 píxeles verticales por celda).
    pub fn rows(&self) -> u16 {
        self.height.div_ceil(2)
    }

    fn pixel(&self, x: u16, y: u16) -> Rgba {
        self.pixels[(y * self.width + x) as usize]
    }
}

/// Sprites disponibles, cargados una sola vez al arrancar la TUI.
pub struct SpriteSet {
    monster: Sprite,
    villager: Sprite,
    chest: Sprite,
    landmark: Sprite,
}

impl SpriteSet {
    /// Carga la primera imagen disponible de cada tipo; si no hay, usa el
    /// arte procedural. Los nombres alternativos permiten soltar assets
    /// propios sin tocar el código.
    pub fn load() -> Self {
        let load_or = |names: &[&str], art: &[&str], max_side: u32, outline: bool| {
            load::load(names, max_side, outline).unwrap_or_else(|| Sprite::from_art(PALETTE, art))
        };
        let small = load::MAX_SIDE;
        SpriteSet {
            monster: load_or(&["enemigo.png", "monster.png"], MONSTER, small, true),
            villager: load_or(&["aventurero.png", "villager.png"], VILLAGER, small, true),
            chest: load_or(&["cofre.png", "chest.png"], CHEST, small, true),
            // El paraje es un fondo: sin contorno, que el borde sobra.
            landmark: load_or(
                &["mapa.png", "mapa.jpeg", "paraje.png", "landmark.png"],
                LANDMARK,
                load::LANDSCAPE_SIDE,
                false,
            ),
        }
    }

    /// Set compartido: se carga una sola vez por proceso.
    pub fn shared() -> &'static SpriteSet {
        SHARED.get_or_init(Self::load)
    }
}

/// Qué mostrar en el panel de escena: sprite y nombre de lo representado.
pub struct Scene<'a> {
    pub sprite: &'a Sprite,
    pub label: String,
    /// El paraje se pinta atenuado: hace de fondo del panel.
    pub backdrop: bool,
}

/// Elige el sprite de la sala: enemigo > habitante > objeto > paraje.
pub fn scene_for<'a>(set: &'a SpriteSet, world: &World, room_id: &str) -> Scene<'a> {
    let mobs = world.mobs_in(room_id);
    if let Some(mob) = mobs.iter().find(|m| m.hostile && m.is_alive()) {
        return Scene {
            sprite: &set.monster,
            label: mob.name.clone(),
            backdrop: false,
        };
    }
    if let Some(mob) = mobs.iter().find(|m| m.is_alive()) {
        return Scene {
            sprite: &set.villager,
            label: mob.name.clone(),
            backdrop: false,
        };
    }
    let Some(room) = world.room(room_id) else {
        return Scene {
            sprite: &set.landmark,
            label: "Paraje".to_string(),
            backdrop: true,
        };
    };
    if let Some(item) = room
        .items
        .iter()
        .find(|i| !world.story.treasure.is_empty() && i.name == world.story.treasure)
    {
        return Scene {
            sprite: &set.chest,
            label: item.name.clone(),
            backdrop: false,
        };
    }
    if let Some(item) = room.items.first() {
        return Scene {
            sprite: &set.chest,
            label: item.name.clone(),
            backdrop: false,
        };
    }
    Scene {
        sprite: &set.landmark,
        label: room.name.clone(),
        backdrop: true,
    }
}

/// Widget que dibuja un sprite con la técnica de medio bloque (`▀`).
pub struct PixelSprite<'a> {
    pub sprite: &'a Sprite,
    /// Atenúa el color para usar el sprite como fondo del panel.
    pub dim: bool,
}

impl Widget for PixelSprite<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        for y in (0..self.sprite.height).step_by(2) {
            let term_y = area.y + y / 2;
            if term_y >= area.bottom() {
                break;
            }
            for x in 0..self.sprite.width {
                let term_x = area.x + x;
                if term_x >= area.right() {
                    break;
                }

                let top = self.sprite.pixel(x, y);
                let bottom = if y + 1 < self.sprite.height {
                    self.sprite.pixel(x, y + 1)
                } else {
                    [0, 0, 0, 0]
                };
                let top_on = top[3] >= 128;
                let bottom_on = bottom[3] >= 128;
                if !top_on && !bottom_on {
                    continue;
                }

                // Píxel superior transparente: se usa el bloque inferior.
                let tint = |px: Rgba| if self.dim { dim(px) } else { px };
                let (ch, fg, bg) = if top_on {
                    (
                        '▀',
                        rgb(tint(top)),
                        if bottom_on {
                            rgb(tint(bottom))
                        } else {
                            Color::Reset
                        },
                    )
                } else {
                    ('▄', rgb(tint(bottom)), Color::Reset)
                };

                if let Some(cell) = buf.cell_mut((term_x, term_y)) {
                    cell.set_char(ch).set_style(Style::default().fg(fg).bg(bg));
                }
            }
        }
    }
}

fn rgb(px: Rgba) -> Color {
    Color::Rgb(px[0], px[1], px[2])
}

/// Deja intacto el alfa: solo oscurece el color, como una capa de fondo.
fn dim(px: Rgba) -> Rgba {
    let fade = |c: u8| (u16::from(c) * 11 / 20) as u8;
    [fade(px[0]), fade(px[1]), fade(px[2]), px[3]]
}

#[cfg(test)]
mod tests;
