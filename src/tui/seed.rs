//! Lectura de la semilla que el jugador escribe a mano en el menú.
//!
//! Acepta hexadecimal con o sin prefijo (`a1b2`, `#a1b2`, `0x10`) y
//! decimal (`42`), que es lo que la gente copia de un mensaje o apunta
//! en un papel.

/// Interpreta una semilla escrita a mano. `None` si no es un número.
pub fn parse_seed(text: &str) -> Option<u64> {
    let text = text.trim();
    let digits = text.trim_start_matches('#');
    if let Some(hex) = digits
        .strip_prefix("0x")
        .or_else(|| digits.strip_prefix("0X"))
    {
        return u64::from_str_radix(hex, 16).ok();
    }
    if digits.is_empty() {
        return None;
    }
    if digits.chars().all(|c| c.is_ascii_digit()) {
        return digits.parse().ok();
    }
    u64::from_str_radix(digits, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::parse_seed;

    #[test]
    fn acepta_hexadecimal_y_decimal() {
        assert_eq!(parse_seed("a1b2"), Some(0xa1b2));
        assert_eq!(parse_seed("#a1b2"), Some(0xa1b2));
        assert_eq!(parse_seed("0x10"), Some(16));
        assert_eq!(parse_seed(" 42 "), Some(42));
    }

    #[test]
    fn rechaza_lo_que_no_es_un_numero() {
        assert_eq!(parse_seed(""), None);
        assert_eq!(parse_seed("#"), None);
        assert_eq!(parse_seed("zz"), None);
        assert_eq!(parse_seed("0x"), None);
    }
}
