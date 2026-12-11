//! Lectura de sprites desde disco: PNG y JPEG.
//!
//! Las ilustraciones suelen traer mucho margen transparente (o blanco) y
//! mucha más resolución de la que puede mostrar una terminal, así que se
//! recorta el contenido, se reduce y se posteriza a pocos colores: a 20
//! píxeles los degradados solo ensucian la silueta.
//!
//! Las criaturas llevan además un contorno oscuro de un píxel que las
//! separa de cualquier fondo.

use std::path::Path;

use image::{imageops, DynamicImage, RgbaImage};

use super::{Rgba, Sprite};

/// Lado máximo tras reducir. Dos píxeles verticales ocupan una celda.
pub(super) const MAX_SIDE: u32 = 20;

/// Los parajes usan la columna derecha entera: más píxeles, más detalle.
pub(super) const LANDSCAPE_SIDE: u32 = 32;

/// Niveles por canal tras el posterizado (look de píxel art).
const LEVELS: u16 = 5;

/// Color del contorno que separa el sprite del fondo.
const OUTLINE: Rgba = [12, 10, 18, 255];

/// Carpetas donde se buscan las imágenes, en orden de preferencia.
const DIRS: [&str; 2] = ["src/sprite/assets", "assets/sprites"];

/// Píxel de fondo: transparente o blanco casi puro.
fn is_background(px: Rgba) -> bool {
    px[3] < 128 || (px[0] >= 245 && px[1] >= 245 && px[2] >= 245)
}

/// Primera imagen existente y decodificable entre las carpetas y nombres.
pub(super) fn load(names: &[&str], max_side: u32, outline: bool) -> Option<Sprite> {
    for dir in DIRS {
        for name in names {
            let path = Path::new(dir).join(name);
            if !path.is_file() {
                continue;
            }
            if let Ok(img) = image::open(&path) {
                return Some(prepare(img, max_side, outline));
            }
        }
    }
    None
}

/// Recorta el fondo, reduce, posteriza y (si toca) dibuja el contorno.
pub(super) fn prepare(img: DynamicImage, max_side: u32, outline: bool) -> Sprite {
    let img = crop(&img);
    // El contorno ocupa un píxel por lado: se reserva antes de reducir.
    let limit = if outline {
        max_side.saturating_sub(2)
    } else {
        max_side
    };
    let mut rgba = fit(img, limit).to_rgba8();
    posterize(&mut rgba);
    if outline {
        rgba = add_outline(&rgba);
    }

    let (width, height) = rgba.dimensions();
    let pixels = rgba.pixels().map(|p| p.0).collect();
    Sprite::from_rgba(width as u16, height as u16, pixels)
}

/// Ajusta la imagen a su contenido, ignorando el margen de fondo.
fn crop(img: &DynamicImage) -> DynamicImage {
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    let mut found = false;

    for (x, y, px) in rgba.enumerate_pixels() {
        if is_background(px.0) {
            continue;
        }
        found = true;
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x + 1);
        y1 = y1.max(y + 1);
    }

    if !found || (x0, y0, x1, y1) == (0, 0, w, h) {
        return img.clone();
    }
    imageops::crop_imm(&rgba, x0, y0, x1 - x0, y1 - y0)
        .to_image()
        .into()
}

/// Reduce la imagen a `max_side` píxeles de lado conservando la proporción.
fn fit(img: DynamicImage, max_side: u32) -> DynamicImage {
    let max = img.width().max(img.height());
    if max <= max_side {
        return img;
    }
    let scale = |side: u32| (u64::from(side) * u64::from(max_side) / u64::from(max)).max(1) as u32;
    // El filtro suave conserva la silueta mejor que «nearest» con fotos.
    img.resize_exact(
        scale(img.width()),
        scale(img.height()),
        imageops::FilterType::Lanczos3,
    )
}

/// Reduce cada canal a `LEVELS` escalones: colores planos, bordes claros.
fn posterize(img: &mut RgbaImage) {
    let step = 255 / (LEVELS - 1);
    for px in img.pixels_mut() {
        for channel in &mut px.0[..3] {
            let value = u16::from(*channel);
            *channel = ((((value + step / 2) / step) * step).min(255)) as u8;
        }
    }
}

/// Añade un píxel de contorno alrededor de la silueta opaca, incluido
/// el borde ampliado: el contenido ya viene recortado al ras.
fn add_outline(img: &RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let mut out = RgbaImage::from_pixel(w + 2, h + 2, image::Rgba([0, 0, 0, 0]));
    imageops::overlay(&mut out, img, 1, 1);

    // Se marca sobre una copia para que el contorno no se propague.
    let solid = |x: u32, y: u32| x < w + 2 && y < h + 2 && out.get_pixel(x, y).0[3] >= 128;
    let mut marks = Vec::new();
    for y in 0..h + 2 {
        for x in 0..w + 2 {
            if solid(x, y) {
                continue;
            }
            let touches = [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ]
            .into_iter()
            .any(|(nx, ny)| solid(nx, ny));
            if touches {
                marks.push((x, y));
            }
        }
    }
    for (x, y) in marks {
        out.put_pixel(x, y, image::Rgba(OUTLINE));
    }
    out
}

#[cfg(test)]
mod tests {
    use image::{DynamicImage, Rgba, RgbaImage};

    use super::*;

    #[test]
    fn recorta_el_margen_de_fondo() {
        let mut img = RgbaImage::from_pixel(8, 8, Rgba([0, 0, 0, 0]));
        for y in 2..6 {
            for x in 3..5 {
                img.put_pixel(x, y, Rgba([200, 0, 0, 255]));
            }
        }

        let sprite = prepare(DynamicImage::ImageRgba8(img), MAX_SIDE, false);
        assert_eq!((sprite.width(), sprite.height), (2, 4));
    }

    #[test]
    fn reduce_imagenes_grandes() {
        let img = RgbaImage::from_pixel(200, 100, Rgba([10, 20, 30, 255]));
        let sprite = prepare(DynamicImage::ImageRgba8(img), MAX_SIDE, false);
        assert_eq!((sprite.width(), sprite.height), (MAX_SIDE as u16, 10));
    }

    #[test]
    fn el_paraje_admite_mas_lado() {
        let img = RgbaImage::from_pixel(400, 300, Rgba([10, 20, 30, 255]));
        let sprite = prepare(DynamicImage::ImageRgba8(img), LANDSCAPE_SIDE, false);
        assert_eq!((sprite.width(), sprite.height), (LANDSCAPE_SIDE as u16, 24));
    }

    #[test]
    fn contornea_y_posteriza() {
        let img = RgbaImage::from_pixel(6, 6, Rgba([200, 60, 60, 255]));
        let sprite = prepare(DynamicImage::ImageRgba8(img), MAX_SIDE, true);

        // 6×6 + 1 píxel de contorno por lado.
        assert_eq!((sprite.width(), sprite.height), (8, 8));
        // El contorno rodea la silueta; las esquinas quedan limpias.
        assert_eq!(sprite.pixel(1, 0), OUTLINE);
        assert_eq!(sprite.pixel(0, 1), OUTLINE);
        assert_eq!(sprite.pixel(0, 0), [0, 0, 0, 0]);
        // El centro conserva el color, ya cuantizado a 5 niveles.
        assert_eq!(sprite.pixel(4, 4), [189, 63, 63, 255]);
    }
}
