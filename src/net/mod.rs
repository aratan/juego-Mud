//! Red: servidor TCP asíncrono para aventureros remotos.
//!
//! El servidor comparte el mundo del juego local y usa el mismo registro
//! de comandos. Es opcional: sin puerto disponible se juega en local.

mod art;
pub(crate) mod client;
pub mod db;
pub mod discovery;
mod exec;
mod fanout;
mod guard;
mod limits;
pub mod matchmaking;
pub(crate) mod protocol;
pub mod relay;
pub mod server;
mod session;
pub mod snapshot;
mod tls;
mod wire;
