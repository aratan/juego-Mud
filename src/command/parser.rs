//! Parser de la línea de entrada del jugador.

/// Convierte una línea de texto en (verbo, argumentos).
/// Devuelve `None` si la línea está vacía o es solo comentario (#).
pub fn parse(input: &str) -> Option<(String, Vec<String>)> {
    let mut parts = input.split_whitespace();
    let verb = parts.next()?.to_lowercase();
    if verb.starts_with('#') {
        return None;
    }
    let args: Vec<String> = parts.map(|a| a.to_lowercase()).collect();
    Some((verb, args))
}
