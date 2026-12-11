//! Arte procedural de los sprites: paleta compartida y matrices 8×8.

use super::Rgba;

/// Paleta compartida por el arte procedural (contraste alto).
pub(super) const PALETTE: &[(char, Rgba)] = &[
    ('o', [16, 14, 26, 255]),    // contorno
    ('r', [214, 40, 57, 255]),   // rojo
    ('y', [255, 214, 84, 255]),  // amarillo
    ('g', [0, 168, 92, 255]),    // verde
    ('G', [0, 96, 70, 255]),     // verde oscuro
    ('s', [255, 204, 170, 255]), // piel
    ('h', [126, 74, 44, 255]),   // pelo/madera
    ('b', [140, 92, 52, 255]),   // madera clara
    ('a', [255, 163, 0, 255]),   // oro
    ('n', [155, 155, 178, 255]), // piedra
    ('w', [255, 255, 255, 255]), // brillo
];

/// Imp con cuernos: lo que suele acechar en la sala.
pub(super) const MONSTER: &[&str] = &[
    "o......o", "oo....oo", ".rrrrrr.", ".ryrryr.", ".rrrrrr.", "..rrrr..", ".r.rr.r.", "o..oo..o",
];

/// Habitante con capa verde.
pub(super) const VILLAGER: &[&str] = &[
    "..oooo..", ".ohhhho.", ".osssoo.", ".osysyo.", ".osssso.", "..o..o..", ".oggggo.", ".og..go.",
];

/// Cofre del tesoro.
pub(super) const CHEST: &[&str] = &[
    "........", "oooooooo", "oyyyyyyo", "oyooooyo", "oyyaayyo", "oooooooo", ".obbbbo.", ".obBbo..",
];

/// Mojón de piedra para salas sin nada especial.
pub(super) const LANDMARK: &[&str] = &[
    "..oooo..", ".onnnno.", ".onwnno.", ".onnnno.", ".onnnno.", ".onnnno.", "ooonnooo", ".obbbbo.",
];
