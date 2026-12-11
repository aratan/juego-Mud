//! Mundo para el modo servidor: sin jugador local ni TUI.
//!
//! Reutiliza el hilo de simulación del motor para que el reino siga vivo
//! (reloj, clima, PNJ) aunque no haya nadie conectado, y expone el mundo
//! y el canal de eventos ambientales que consume el servidor TCP.

use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;

use tokio::sync::broadcast;

use crate::util::Rng;
use crate::world::{generator, World};

use super::sim;

/// Reino compartido con su simulación en marcha.
pub struct StandaloneWorld {
    world: Arc<Mutex<World>>,
    ambient: broadcast::Sender<String>,
    stop: Option<mpsc::Sender<()>>,
    handle: Option<thread::JoinHandle<()>>,
}

impl StandaloneWorld {
    /// Genera el reino de `seed` y arranca su simulación.
    pub fn generate(seed: u64) -> Self {
        let mut rng = Rng::seeded(seed);
        let world = Arc::new(Mutex::new(generator::generate(&mut rng)));
        let (ambient, _) = broadcast::channel(32);
        let (stop, handle) = sim::spawn(Arc::clone(&world), ambient.clone());
        Self {
            world,
            ambient,
            stop: Some(stop),
            handle: Some(handle),
        }
    }

    pub fn world(&self) -> Arc<Mutex<World>> {
        Arc::clone(&self.world)
    }

    pub fn ambient(&self) -> broadcast::Sender<String> {
        self.ambient.clone()
    }
}

impl Drop for StandaloneWorld {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}
