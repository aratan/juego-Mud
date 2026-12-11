//! Simulación del mundo en un hilo propio: reloj, clima y deambular de
//! los PNJ, aunque no haya nadie jugando.

use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use tokio::sync::broadcast;

use crate::ui;
use crate::util::Rng;
use crate::world::{lock, World};

/// Cada cuánto late la simulación del mundo (sin jugadores).
const SIM_TICK: Duration = Duration::from_secs(5);

/// Frases ambientales del mundo simulado; `{hora}` se sustituye.
const AMBIENT: [&str; 6] = [
    "Un cuervo cruza el cielo de {hora} y nadie lo mira.",
    "A lo lejos, una campana marca la hora ({hora}) en el reino.",
    "El viento arrastra rumores: alguien vio algo moverse en la espesura.",
    "Un comerciante cierra su puesto antes de lo previsto.",
    "Las antorchas de la plaza parpadean pese a que no hay viento.",
    "Alguien canta desafinado en una taberna cercana… y luego calla.",
];

/// Lanza el hilo que hace vivir al mundo. Se detiene al soltar el canal.
pub(super) fn spawn(
    world: Arc<Mutex<World>>,
    ambient: broadcast::Sender<String>,
) -> (mpsc::Sender<()>, thread::JoinHandle<()>) {
    let (tx, rx) = mpsc::channel::<()>();
    let handle = thread::spawn(move || {
        let mut rng = Rng::new();
        let mut ticks: u32 = 0;
        loop {
            match rx.recv_timeout(SIM_TICK) {
                Ok(()) | Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {}
            }

            ticks += 1;
            let minutes = rng.range(1, 3) as u32;
            let (weather, hour) = {
                let mut world = lock(&world);
                let change = world.tick(&mut rng, minutes);
                (change, world.clock.hour())
            };

            if let Some(weather) = weather {
                announce(
                    &format!("El cielo cambia: ahora hay {}.", weather.scenery()),
                    &ambient,
                );
            }
            if ticks.is_multiple_of(8) && rng.chance(45) {
                let line = rng
                    .pick(&AMBIENT)
                    .replace("{hora}", &format!("{:02}:00", hour));
                announce(&line, &ambient);
            }
        }
    });
    (tx, handle)
}

/// Publica un evento ambiental en la crónica local y en los clientes TCP.
/// Si no hay nadie escuchando, el envío falla sin consecuencias.
fn announce(line: &str, ambient: &broadcast::Sender<String>) {
    ui::dim(line);
    let _ = ambient.send(line.to_string());
}
