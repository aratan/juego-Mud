//! La historia generada para cada partida: reino, tesoro y guardián.

/// Resumen de la historia de la partida, generada proceduralmente.
#[derive(Debug, Clone, Default)]
pub struct Story {
    /// Nombre del reino (p. ej. «Valdoria»).
    pub kingdom: String,
    /// Nombre del tesoro que el jugador debe recuperar.
    pub treasure: String,
    /// Id de la sala donde descansa el tesoro.
    pub treasure_room: String,
    /// Nombre de la criatura que custodia el tesoro.
    pub guardian: String,
}
