//! Normalización de texto para comparar nombres escritos por el jugador.
//!
//! El parser ya pasa a minúsculas, pero «balsamo» no encontraba
//! «bálsamo de campaña». Aquí se pliegan las tildes y la ñ a su forma
//! base para que ambas grafías coincidan.

/// Pasa a minúsculas y elimina diacríticos («BÁLSAMO» → `"balsamo"`).
pub fn normalize(input: &str) -> String {
    input.to_lowercase().chars().map(fold).collect()
}

/// Da la letra base de un carácter acentuado; el resto pasa igual.
fn fold(c: char) -> char {
    match c {
        'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pliega_tildes_y_mayusculas() {
        assert_eq!(normalize("Bálsamo de Campaña"), "balsamo de campana");
        assert_eq!(normalize("colmillo del guardián"), "colmillo del guardian");
    }

    #[test]
    fn deja_intacto_lo_que_ya_es_ascii() {
        assert_eq!(normalize("Elixir de Furia"), "elixir de furia");
    }
}
