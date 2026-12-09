//! Historia de la partida: reino, tesoro y guardián.

use crate::util::Rng;
use crate::world::Story;

use super::content::{GUARDIANS, KINGDOMS, TREASURES};

/// Crea la historia de la partida (reino, tesoro y guardián).
/// La sala del tesoro se fija después, al conocer el mapa.
pub(super) fn generate_story(rng: &mut Rng) -> Story {
    Story {
        kingdom: rng.pick(&KINGDOMS).to_string(),
        treasure: rng.pick(&TREASURES).to_string(),
        treasure_room: String::new(),
        guardian: rng.pick(&GUARDIANS).to_string(),
    }
}

/// Sustituye los marcadores de una plantilla por datos de la historia.
pub(super) fn fill(template: &str, story: &Story) -> String {
    template
        .replace("{reino}", &story.kingdom)
        .replace("{tesoro}", &story.treasure)
        .replace("{guardian}", &story.guardian)
}

/// Pone en mayúscula la primera letra (para frases completas).
pub(super) fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}
