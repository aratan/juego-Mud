//! Pruebas de los sprites procedurales y del widget.

use ratatui::{buffer::Buffer, layout::Rect, style::Color, widgets::Widget};

use super::art::{CHEST, LANDMARK, MONSTER, PALETTE, VILLAGER};
use super::load::{LANDSCAPE_SIDE, MAX_SIDE};
use super::{PixelSprite, Sprite};

#[test]
fn arte_procedural_es_rectangular() {
    for art in [MONSTER, VILLAGER, CHEST, LANDMARK] {
        let sprite = Sprite::from_art(PALETTE, art);
        assert_eq!((sprite.width(), sprite.height), (8, 8));
        assert_eq!(sprite.rows(), 4);
    }
}

#[test]
fn carga_los_assets_del_repositorio() {
    // Ilustraciones incluidas en `src/sprite/assets/`: se recortan y reducen.
    for (name, max, outline) in [
        ("enemigo.png", MAX_SIDE, true),
        ("aventurero.png", MAX_SIDE, true),
        ("mapa.png", LANDSCAPE_SIDE, false),
    ] {
        let sprite =
            super::load::load(&[name], max, outline).unwrap_or_else(|| panic!("falta {name}"));
        assert!(
            sprite.width() > 4 && sprite.height > 4,
            "{name} demasiado pequeño"
        );
        assert!(
            sprite.width() <= max as u16 && sprite.height <= max as u16,
            "{name} demasiado grande"
        );
    }
}

#[test]
fn widget_pinta_medios_bloques() {
    let sprite = Sprite::from_art(PALETTE, MONSTER);
    let area = Rect::new(0, 0, 8, 4);
    let mut buf = Buffer::empty(area);
    PixelSprite {
        sprite: &sprite,
        dim: false,
    }
    .render(area, &mut buf);

    // Fila 0: contorno sobre contorno; debajo, píxel inferior con `▄`.
    assert_eq!(buf[(0, 0)].symbol(), "▀");
    assert_eq!(buf[(0, 0)].fg, Color::Rgb(16, 14, 26));
    assert_eq!(buf[(1, 0)].symbol(), "▄");
    assert_eq!(buf[(1, 0)].fg, Color::Rgb(16, 14, 26));
}

#[test]
fn el_fondo_se_atenua() {
    let sprite = Sprite::from_art(PALETTE, MONSTER);
    let area = Rect::new(0, 0, 8, 4);
    let mut buf = Buffer::empty(area);
    PixelSprite {
        sprite: &sprite,
        dim: true,
    }
    .render(area, &mut buf);

    // El mismo contorno, al 55 %: 16→8, 14→7, 26→14.
    assert_eq!(buf[(0, 0)].fg, Color::Rgb(8, 7, 14));
}
