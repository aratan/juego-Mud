//! Sprites de la sala en la salida de los clientes telnet.
//!
//! Los comandos que muestran o cambian de sala terminan con el dibujo de
//! lo que hay en ella: el mismo sprite que pinta el panel de escena de la
//! TUI, escrito con escapes ANSI de color 24 bits.

use std::io;
use std::sync::{Arc, Mutex};

use tokio::io::AsyncWriteExt;
use tokio::net::tcp::OwnedWriteHalf;

use crate::sprite::{self, SpriteSet};
use crate::world::{self, World};

/// Comandos tras los cuales merece la pena redibujar la sala.
pub(super) fn is_view_command(verb: &str) -> bool {
    matches!(
        verb,
        "mirar" | "l" | "look" | "observar" | "ir" | "go" | "move" | "moverse"
    )
}

/// Escribe el sprite de la sala al final del flujo del cliente.
pub(super) async fn write_room_art(
    writer: &mut OwnedWriteHalf,
    world: &Arc<Mutex<World>>,
    room_id: &str,
) -> io::Result<()> {
    let art = {
        let world = world::lock(world);
        let scene = sprite::scene_for(SpriteSet::shared(), &world, room_id);
        let mut bytes = Vec::new();
        sprite::telnet::write_sprite(&mut bytes, scene.sprite)?;
        bytes
    };
    writer.write_all(&art).await?;
    writer.flush().await
}
