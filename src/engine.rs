//! Lógica del juego: mundo, jugador, despacho de comandos y fin de partida.
//!
//! El bucle de la interfaz (TUI) vive en el módulo `tui`; el motor sólo
//! procesa comandos y mantiene el estado. El mundo se comparte con el
//! servidor TCP (`net`) para que los jugadores remotos vean el mismo
//! reino, y un hilo de simulación lo hace avanzar aunque no haya nadie
//! jugando.

use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use crate::ai::{self, Client};
use crate::command::{self, commands, Command, Context, Outcome};
use crate::player::Player;
use crate::ui;
use crate::util::Rng;
use crate::world::{generator, lock, Mob, World};

use tokio::sync::broadcast;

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

pub struct Game {
    world: Arc<Mutex<World>>,
    player: Player,
    commands: Vec<Box<dyn Command>>,
    rng: Rng,
    /// Cliente de IA (el endpoint puede no existir; hay plantillas).
    ai: Client,
    running: bool,
    /// Semilla del mundo generado (para compartir partidas).
    world_seed: u64,
    /// Canal para detener el hilo de simulación al cerrar la partida.
    sim_stop: Option<mpsc::Sender<()>>,
    sim_handle: Option<thread::JoinHandle<()>>,
    /// Eventos ambientales del mundo simulado para los clientes TCP.
    ambient: broadcast::Sender<String>,
}

impl Game {
    pub fn new() -> Self {
        let mut rng = Rng::new();
        let world_seed = rng.seed();
        let world = Arc::new(Mutex::new(generator::generate(&mut rng)));
        let start = lock(&world).start().to_string();
        let (ambient, _) = broadcast::channel(32);
        let (sim_stop, sim_handle) = spawn_simulation(Arc::clone(&world), ambient.clone());
        Game {
            world,
            player: Player::new("Aventurero", &start),
            commands: commands::all(),
            rng,
            ai: Client::new(ai::Config::from_env()),
            running: true,
            world_seed,
            sim_stop: Some(sim_stop),
            sim_handle: Some(sim_handle),
            ambient,
        }
    }

    /// Vista bloqueada del mundo para la interfaz.
    pub fn world(&self) -> MutexGuard<'_, World> {
        lock(&self.world)
    }

    /// Handle compartido del mundo (lo usa el servidor TCP).
    pub fn world_handle(&self) -> Arc<Mutex<World>> {
        Arc::clone(&self.world)
    }

    /// Emisor de eventos ambientales de la simulación (lo usa la red).
    pub fn ambient_handle(&self) -> broadcast::Sender<String> {
        self.ambient.clone()
    }

    pub fn player(&self) -> &Player {
        &self.player
    }

    /// `true` cuando la partida ha terminado (salida o muerte).
    pub fn finished(&self) -> bool {
        !self.running
    }

    /// Mensajes iniciales de la partida.
    pub fn intro(&mut self) {
        let (kingdom, clock, weather, situation) = {
            let world = lock(&self.world);
            (
                world.story.kingdom.clone(),
                world.clock,
                world.weather,
                world.situation(&self.player),
            )
        };
        let room = {
            let world = lock(&self.world);
            world
                .room(&self.player.room)
                .map(|r| r.name.clone())
                .unwrap_or_else(|| "una sala sin nombre".to_string())
        };

        ui::banner(&kingdom);
        ui::text(&format!("Te despiertas en {}…", room));
        ui::dim(&format!(
            "Mundo #{:x} · {} · clima {}",
            self.world_seed, clock, weather
        ));
        ui::dim(&situation);
        self.look_around();
    }

    /// Busca y ejecuta un comando (también direcciones sueltas).
    pub fn dispatch(&mut self, verb: &str, args: Vec<String>) {
        let outcome = {
            let mut world = lock(&self.world);
            let ctx = &mut Context {
                player: &mut self.player,
                world: &mut world,
                rng: &mut self.rng,
                ai: Some(&self.ai),
            };
            command::run(&self.commands, ctx, verb, &args)
        };

        if outcome == Outcome::Quit {
            self.running = false;
            return;
        }

        // Fin de partida por muerte tras cualquier acción.
        if self.player.is_dead() {
            ui::error("Caes rendido en el suelo… Tu aventura ha terminado.");
            ui::dim("Consejo: habla con los PNJ antes de meterte con hostiles.");
            self.running = false;
            return;
        }

        self.after_action();
    }

    /// Lo que ocurre después de cada acción: victoria y vida ambiental
    /// de los PNJ. El paso del tiempo lo lleva el hilo de simulación.
    fn after_action(&mut self) {
        let room_id = self.player.room.clone();
        let (treasure, kingdom, friends) = {
            let world = lock(&self.world);
            (
                world.story.treasure.clone(),
                world.story.kingdom.clone(),
                world
                    .mobs_in(&room_id)
                    .into_iter()
                    .filter(|m| !m.hostile && m.is_alive())
                    .collect::<Vec<Mob>>(),
            )
        };

        // Victoria: el tesoro de la historia, en el inventario.
        if !treasure.is_empty() && self.player.find_item(&treasure).is_some() {
            ui::success(&format!("¡Has recuperado {}!", treasure));
            ui::text(&format!(
                "El reino de {} recordará tu nombre. ¡Has ganado la partida!",
                kingdom
            ));
            self.running = false;
            return;
        }

        // Vida ambiental: si hay dos PNJ amistosos en la sala, charlan.
        if friends.len() < 2 || !self.rng.chance(12) {
            return;
        }
        let line = {
            let world = lock(&self.world);
            match ai::chatter(&self.ai, &friends[0], &friends[1], &world, &self.player) {
                Ok(line) => line,
                Err(_) => ai::offline_chatter(&mut self.rng, &friends[0], &friends[1], &world),
            }
        };
        ui::dim(&format!("Mientras tanto: {}", line));
    }

    pub fn look_around(&mut self) {
        let mut world = lock(&self.world);
        let ctx = &mut Context {
            player: &mut self.player,
            world: &mut world,
            rng: &mut self.rng,
            ai: Some(&self.ai),
        };
        commands::look::look_around(ctx);
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        if let Some(stop) = self.sim_stop.take() {
            let _ = stop.send(());
        }
        if let Some(handle) = self.sim_handle.take() {
            let _ = handle.join();
        }
    }
}

/// Lanza el hilo que hace vivir al mundo (reloj, clima y PNJ) aunque no
/// haya jugadores conectados. Se detiene al soltar el canal.
fn spawn_simulation(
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
