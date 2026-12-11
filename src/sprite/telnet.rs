//! Sprites para clientes telnet: medios bloques con color ANSI 24 bits.
//!
//! A diferencia de una TUI, aquí no se posiciona el cursor de forma
//! absoluta: el sprite se escribe al final del flujo (con CRLF) para no
//! pisar las líneas que el cliente acaba de recibir.

use std::io::{self, Write};

use super::Sprite;

/// Escribe el sprite con escapes ANSI (`▀`/`▄`) y `\r\n` por fila.
pub fn write_sprite<W: Write>(out: &mut W, sprite: &Sprite) -> io::Result<()> {
    for y in (0..sprite.height).step_by(2) {
        let mut line = String::new();
        for x in 0..sprite.width {
            let top = sprite.pixel(x, y);
            let bottom = if y + 1 < sprite.height {
                sprite.pixel(x, y + 1)
            } else {
                [0, 0, 0, 0]
            };
            let top_on = top[3] >= 128;
            let bottom_on = bottom[3] >= 128;

            // Celda vacía: un espacio conserva la alineación del dibujo.
            if !top_on && !bottom_on {
                line.push(' ');
                continue;
            }

            let (ch, fg, bg) = if top_on {
                ('▀', top, bottom)
            } else {
                ('▄', bottom, [0, 0, 0, 0])
            };
            if fg[3] >= 128 {
                line.push_str(&format!("\x1b[38;2;{};{};{}m", fg[0], fg[1], fg[2]));
            } else {
                line.push_str("\x1b[39m");
            }
            if bg[3] >= 128 {
                line.push_str(&format!("\x1b[48;2;{};{};{}m", bg[0], bg[1], bg[2]));
            } else {
                line.push_str("\x1b[49m");
            }
            line.push(ch);
        }
        line.push_str("\x1b[0m\r\n");
        out.write_all(line.as_bytes())?;
    }
    out.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escribe_color_ansi_y_crlf() {
        let sprite = Sprite::from_art(super::super::art::PALETTE, super::super::art::MONSTER);
        let mut out = Vec::new();
        write_sprite(&mut out, &sprite).unwrap();
        let text = String::from_utf8(out).unwrap();

        assert_eq!(text.matches("\r\n").count(), 4);
        assert!(text.contains("\x1b[38;2;"));
        assert!(text.ends_with("\x1b[0m\r\n"));
    }
}
