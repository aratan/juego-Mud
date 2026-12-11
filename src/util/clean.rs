//! Saneado de lo que llega de la red: nombres y chat.
//!
//! Los mensajes acaban en la crónica de otros aventureros, así que un
//! escape ANSI o un carácter de control podría romper la pantalla de
//! todos. Aquí se quitan antes de guardarlos.

use std::iter::Peekable;
use std::str::Chars;

/// Longitud máxima de un nombre de aventurero.
pub const NAME_MAX: usize = 24;

/// Devuelve `text` sin controles ni secuencias ANSI y recortado a `max`
/// caracteres (los controles se cambian por un espacio).
pub fn clean(text: &str, max: usize) -> String {
    let mut out = String::new();
    let mut count = 0;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' || c == '\u{9b}' {
            skip_sequence(&mut chars, c);
            continue;
        }
        // Controles y espacios repetidos se funden en uno solo.
        if c.is_control() || c == ' ' {
            if !out.ends_with(' ') && !out.is_empty() {
                out.push(' ');
            }
            continue;
        }
        out.push(c);
        count += 1;
        if count >= max {
            break;
        }
    }
    out.trim().to_string()
}

/// Salta una secuencia ANSI completa a partir de su introductor.
fn skip_sequence(chars: &mut Peekable<Chars<'_>>, esc: char) {
    match chars.peek() {
        // CSI: ESC [ parámetros letra final (@ a ~). El 0x9b ya es CSI.
        Some('[') | Some('\u{9b}') => {
            chars.next();
            for c in chars.by_ref() {
                if ('@'..='~').contains(&c) {
                    break;
                }
            }
        }
        // OSC: ESC ] ... BEL o ESC \.
        Some(']') => {
            chars.next();
            while let Some(c) = chars.next() {
                if c == '\u{7}' {
                    break;
                }
                if c == '\u{1b}' {
                    if chars.peek() == Some(&'\\') {
                        chars.next();
                    }
                    break;
                }
            }
        }
        // Escape de dos caracteres (ESC c, ESC 7, …).
        Some(_) => {
            chars.next();
        }
        None => {}
    }
    let _ = esc;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quita_colores_y_controles() {
        let raw = "\u{1b}[31mHola\u{1b}[0m mundo\r\n";
        assert_eq!(clean(raw, 240), "Hola mundo");
        assert_eq!(clean("a\u{7}b\u{1b}[2Jc", 240), "a bc");
        assert_eq!(clean("hola  \u{7} mundo", 240), "hola mundo");
    }

    #[test]
    fn corta_sin_partir_caracteres() {
        assert_eq!(clean("ñandú valiente", 5), "ñandú");
        assert_eq!(clean("corto", 24), "corto");
    }

    #[test]
    fn un_nombre_no_puede_quedar_vacio_ni_tener_escapes() {
        assert_eq!(clean("\u{1b}[2J   ", NAME_MAX), "");
        assert_eq!(clean("A\u{1b}[1mna", NAME_MAX), "Ana");
    }
}
