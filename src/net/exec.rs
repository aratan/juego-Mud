//! Puente entre el servidor TCP y el motor: ejecuta un comando en un
//! hilo bloqueante (algunos, como hablar con la IA, pueden tardar) y
//! captura sus mensajes para el cliente remoto.

use std::io;
use std::sync::{Arc, Mutex};

use crate::ai;
use crate::command::{self, commands, Context, Outcome};
use crate::player::Player;
use crate::ui::{self, LogEntry};
use crate::util::Rng;
use crate::world::{self, World};

pub(super) async fn execute(
    world: Arc<Mutex<World>>,
    player: Player,
    rng: Rng,
    verb: String,
    args: Vec<String>,
) -> io::Result<(Player, Rng, Outcome, Vec<LogEntry>, bool)> {
    tokio::task::spawn_blocking(move || {
        let mut world = world::lock(&world);
        let ai = ai::Client::new(ai::Config::from_env());
        let commands = commands::all();
        let mut player = player;
        let mut rng = rng;

        let (outcome, lines) = {
            let ctx = &mut Context {
                player: &mut player,
                world: &mut world,
                rng: &mut rng,
                ai: Some(&ai),
            };
            ui::capture(|| command::run(&commands, ctx, &verb, &args))
        };

        let treasure = world.story.treasure.clone();
        let won = !treasure.is_empty() && player.find_item(&treasure).is_some();
        (player, rng, outcome, lines, won)
    })
    .await
    .map_err(|e| io::Error::other(e.to_string()))
}
