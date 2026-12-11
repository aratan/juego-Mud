//! Utilidades varias.

pub mod clean;
pub mod rng;
pub mod text;

pub use clean::{clean, NAME_MAX};
pub use rng::Rng;
pub use text::normalize;
