//! Lógica del juego: mundo, jugador, despacho de comandos y fin de partida.
//!
//! El bucle de la interfaz (TUI) vive en el módulo `tui`; el motor sólo
//! procesa comandos y mantiene el estado. El mundo se comparte con el
//! servidor TCP (`net`) para que los jugadores remotos vean el mismo
//! reino, y un hilo de simulación (`sim`) lo hace avanzar aunque no haya
//! nadie jugando.
//!
//! La partida se guarda sola después de cada acción: no hay que buscar
//! un comando para no perder el progreso.

mod events;
mod nearby;
mod portal;
mod remote;
mod sim;
mod social;
mod standalone;
mod turn;

pub use standalone::StandaloneWorld;

use std::collections::HashSet;
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Instant;

use tokio::sync::broadcast;

use crate::ai::{self, Client};
use crate::command::{commands, Command};
use crate::contracts::Ending;
use crate::player::Player;
use crate::save;
use crate::ui;
use crate::util::Rng;
use crate::world::{generator, lock, World};

pub struct Game {
    world: Arc<Mutex<World>>,
    player: Player,
    commands: Vec<Box<dyn Command>>,
    rng: Rng,
    /// Cliente de IA (el endpoint puede no existir; hay plantillas).
    ai: Client,
    running: bool,
    /// Cómo terminó la partida, si terminó por muerte o victoria.
    ending: Option<Ending>,
    /// Semilla del mundo generado (para compartir partidas).
    world_seed: u64,
    /// `true` si la partida viene de un guardado.
    resumed: bool,
    /// Ya se avisó de que no se puede escribir el guardado.
    save_warned: bool,
    /// Salas exploradas en esta partida (o en la guardada).
    visited: HashSet<String>,
    /// Comandos ejecutados: alimenta las estadísticas del epílogo.
    turns: u32,
    /// Momento en que empezó (o se retomó) la partida.
    started: Instant,
    /// Canal para detener el hilo de simulación al cerrar la partida.
    sim_stop: Option<mpsc::Sender<()>>,
    sim_handle: Option<thread::JoinHandle<()>>,
    /// Eventos ambientales del mundo simulado para los clientes TCP.
    ambient: broadcast::Sender<String>,
    /// Último mensaje social ya mostrado en la crónica.
    last_chat: u64,
    /// Sala cuya compañía se está siguiendo (vacía = aún sin mirar).
    company_room: String,
    /// Aventureros que había en la sala en la última comprobación.
    company: Vec<String>,
    /// Sala cuyas salas contiguas se están siguiendo.
    near_room: String,
    /// Aventureros en salas contiguas (sala, nombre) en la última foto.
    near: Vec<(String, String)>,
    /// `true` mientras el portal está conectado a otra simulación.
    online: bool,
    /// Conexión remota del portal, si la hay.
    remote: Option<remote::Remote>,
    /// Dirección por defecto de la simulación del portal.
    remote_addr: String,
    /// Evita reconectar al instante si se salió del portal remoto.
    portal_armed: bool,
    /// Escucha de simulaciones anunciadas en la red local.
    discovery: Option<crate::net::discovery::Discovery>,
    /// Hay que ofrecer el selector de simulaciones al entrar al portal.
    portal_pending: bool,
}

impl Game {
    pub fn new() -> Self {
        Game::with_seed(None)
    }

    /// Partida nueva. Con `seed`, el mundo es siempre el mismo.
    pub fn with_seed(seed: Option<u64>) -> Self {
        let mut rng = Rng::seeded(seed.unwrap_or_else(|| Rng::new().seed()));
        let world_seed = rng.seed();
        let world = generator::generate(&mut rng);
        let mut player = Player::new("Aventurero", world.start());
        player.quests.start(&world);
        let mut visited = HashSet::new();
        visited.insert(player.room.clone());
        Game::assemble(world, player, world_seed, false, visited, 0)
    }

    /// Retoma la partida guardada en disco.
    pub fn resume() -> Result<Self, save::SaveError> {
        let saved = save::read()?;
        let world = saved.restore();
        let visited = saved.visited.iter().cloned().collect();
        Ok(Game::assemble(
            world,
            saved.player.clone(),
            saved.seed,
            true,
            visited,
            saved.turns,
        ))
    }

    fn assemble(
        world: World,
        player: Player,
        seed: u64,
        resumed: bool,
        visited: HashSet<String>,
        turns: u32,
    ) -> Self {
        let world = Arc::new(Mutex::new(world));
        let (ambient, _) = broadcast::channel(32);
        let (sim_stop, sim_handle) = sim::spawn(Arc::clone(&world), ambient.clone());
        Game {
            world,
            player,
            commands: commands::all(),
            rng: Rng::new(),
            ai: Client::new(ai::Config::from_env()),
            running: true,
            ending: None,
            world_seed: seed,
            resumed,
            save_warned: false,
            visited,
            turns,
            started: Instant::now(),
            sim_stop: Some(sim_stop),
            sim_handle: Some(sim_handle),
            ambient,
            last_chat: 0,
            company_room: String::new(),
            company: Vec::new(),
            near_room: String::new(),
            near: Vec::new(),
            online: false,
            remote: None,
            remote_addr: String::new(),
            portal_armed: true,
            discovery: None,
            portal_pending: false,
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

    /// Salas exploradas (incluye las de una partida cargada).
    pub fn rooms_visited(&self) -> usize {
        self.visited.len()
    }

    /// Comandos ejecutados en la partida.
    pub fn turns(&self) -> u32 {
        self.turns
    }

    /// `true` cuando la partida ha terminado (salida, muerte o victoria).
    pub fn finished(&self) -> bool {
        !self.running
    }

    /// Motivo del final, si lo hubo. `None` = el jugador salió a propósito.
    pub fn ending(&self) -> Option<Ending> {
        self.ending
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
        if self.resumed {
            ui::text(&format!("Retomas la aventura en {}…", room));
        } else {
            ui::text(&format!("Te despiertas en {}…", room));
        }
        ui::dim(&format!(
            "Mundo #{:x} · {} · clima {}",
            self.world_seed, clock, weather
        ));
        ui::dim(&situation);
        self.look_around();
    }
}
