//! Servidor TCP del MUD: cada conexión es un aventurero más sobre el
//! mismo mundo generado por el juego local. Usa el mismo registro de
//! comandos que la TUI y captura sus mensajes para enviarlos al cliente.
//!
//! Es opcional: si el puerto no se puede abrir, el juego local sigue
//! funcionando sin red.

use std::io;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::broadcast;

use crate::ai;
use crate::command::{self, commands, Context, Outcome};
use crate::player::Player;
use crate::ui::{self, LogEntry};
use crate::util::Rng;
use crate::world::{self, World};

/// Arranca el servidor en un hilo con su propio runtime de Tokio.
/// Devuelve error solo si el puerto no se puede reservar.
pub fn spawn(
    world: Arc<Mutex<World>>,
    ambient: broadcast::Sender<String>,
    addr: SocketAddr,
) -> io::Result<()> {
    let listener = std::net::TcpListener::bind(addr)?;
    listener.set_nonblocking(true)?;

    std::thread::spawn(move || {
        let runtime = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(e) => {
                eprintln!("No se pudo crear el runtime TCP: {e}");
                return;
            }
        };
        if let Err(e) = runtime.block_on(serve(listener, world, ambient)) {
            eprintln!("Servidor TCP detenido: {e}");
        }
    });
    Ok(())
}

async fn serve(
    listener: std::net::TcpListener,
    world: Arc<Mutex<World>>,
    ambient: broadcast::Sender<String>,
) -> io::Result<()> {
    let listener = TcpListener::from_std(listener)?;
    loop {
        match listener.accept().await {
            Ok((socket, peer)) => {
                let world = Arc::clone(&world);
                let ambient = ambient.clone();
                tokio::spawn(async move {
                    if let Err(e) = handle(socket, world, ambient, peer).await {
                        eprintln!("Conexión {peer} terminada: {e}");
                    }
                });
            }
            Err(e) => {
                eprintln!("Error aceptando conexión: {e}");
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
        }
    }
}

/// Atiende a un aventurero remoto hasta que sale, muere o encuentra el
/// tesoro del reino.
async fn handle(
    socket: TcpStream,
    world: Arc<Mutex<World>>,
    ambient: broadcast::Sender<String>,
    peer: SocketAddr,
) -> io::Result<()> {
    let (read_half, mut writer) = socket.into_split();
    let mut reader = BufReader::new(read_half);
    let mut ambient = ambient.subscribe();

    send(
        &mut writer,
        "===================================================\r\n \
         BIENVENIDO A LAS CRÓNICAS DEL REINO\r\n\
         ===================================================",
    )
    .await?;

    let name = loop {
        writer
            .write_all(b"\r\nTu nombre, aventurero:\r\n> ")
            .await?;
        writer.flush().await?;
        let Some(line) = read_line(&mut reader).await? else {
            return Ok(());
        };
        let name: String = line.trim().chars().take(24).collect();
        if !name.is_empty() {
            break name;
        }
    };

    let (start, kingdom, clock, period, weather) = {
        let world = world::lock(&world);
        (
            world.start().to_string(),
            world.story.kingdom.clone(),
            world.clock.to_string(),
            world.clock.period(),
            world.weather,
        )
    };
    writer.write_all(b"\r\n").await?;
    ui::dim(&format!("▸ {name} se conecta desde {peer}"));

    let mut player = Player::new(&name, &start);
    let mut rng = Rng::new();

    send(
        &mut writer,
        &format!(
            "Bienvenido al reino de {kingdom}, {name}. Es de {period} ({clock}) y el cielo \
             está {weather}. Escribe «ayuda» o «salir»."
        ),
    )
    .await?;

    // Primera mirada a la sala de inicio.
    let (p, r, _, lines, _) =
        execute(Arc::clone(&world), player, rng, "mirar".into(), Vec::new()).await?;
    player = p;
    rng = r;
    write_lines(&mut writer, &lines).await?;

    // Mientras espera una orden, atiende también los eventos ambientales
    // del mundo simulado para que el jugador remoto los vea en vivo.
    let mut ambient_open = true;
    loop {
        writer.write_all(b"\r\n> ").await?;
        writer.flush().await?;

        let line = if ambient_open {
            tokio::select! {
                line = read_line(&mut reader) => line?,
                event = ambient.recv() => {
                    match event {
                        Ok(text) => {
                            send(&mut writer, &format!("[mundo] {text}")).await?;
                            continue;
                        }
                        // Emisor cerrado: se deja de escuchar y se sigue
                        // leyendo órdenes con normalidad.
                        Err(_) => {
                            ambient_open = false;
                            read_line(&mut reader).await?
                        }
                    }
                }
            }
        } else {
            read_line(&mut reader).await?
        };

        let Some(line) = line else {
            break;
        };
        let Some((verb, args)) = command::parse(&line) else {
            continue;
        };

        let (p, r, outcome, lines, won) =
            execute(Arc::clone(&world), player, rng, verb, args).await?;
        player = p;
        rng = r;
        write_lines(&mut writer, &lines).await?;

        if outcome == Outcome::Quit {
            break;
        }
        if player.is_dead() {
            send(&mut writer, "Caes rendido… tu aventura ha terminado.").await?;
            break;
        }
        if won {
            send(
                &mut writer,
                "¡Has recuperado el tesoro! El reino recordará tu nombre.",
            )
            .await?;
            break;
        }
    }

    ui::dim(&format!("▸ {name} abandona el reino ({peer})"));
    Ok(())
}

/// Ejecuta un comando en un hilo bloqueante (algunos, como hablar con la
/// IA, pueden tardar) capturando sus mensajes para el cliente remoto.
async fn execute(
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

/// Lee una línea con `\n` o `\r\n`. `None` = cliente desconectado.
async fn read_line(
    reader: &mut BufReader<tokio::net::tcp::OwnedReadHalf>,
) -> io::Result<Option<String>> {
    let mut line = String::new();
    if reader.read_line(&mut line).await? == 0 {
        return Ok(None);
    }
    Ok(Some(line))
}

/// Envía una línea de texto con terminación CRLF.
async fn send(writer: &mut tokio::net::tcp::OwnedWriteHalf, text: &str) -> io::Result<()> {
    for line in text.lines() {
        writer.write_all(line.as_bytes()).await?;
        writer.write_all(b"\r\n").await?;
    }
    writer.flush().await
}

async fn write_lines(
    writer: &mut tokio::net::tcp::OwnedWriteHalf,
    lines: &[LogEntry],
) -> io::Result<()> {
    for entry in lines {
        writer.write_all(entry.text.as_bytes()).await?;
        writer.write_all(b"\r\n").await?;
    }
    writer.flush().await
}
