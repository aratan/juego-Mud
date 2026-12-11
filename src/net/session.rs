//! Sesión de un aventurero remoto: nombre, presencia, chat y comandos.
//!
//! El jugador vive en esta tarea; el reino (`World`) es compartido. Cada
//! turno se sincroniza el espejo de la presencia para que los demás lo
//! vean, puedan hablarle y comerciar con él, y se reparten los mensajes
//! nuevos (que también se copian a SQLite).

use std::io;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::sync::broadcast;

use crate::command::{self, Outcome};
use crate::player::Player;
use crate::ui;
use crate::util::Rng;
use crate::world::{self, social::ChatMessage, World};

use super::art::{self, write_room_art};
use super::db::Db;
use super::exec::execute;
use super::guard::SessionGuard;
use super::{fanout, snapshot, wire};

/// Atiende a un aventurero remoto hasta que sale, muere o encuentra el
/// tesoro del reino.
pub(super) async fn handle(
    socket: TcpStream,
    world: Arc<Mutex<World>>,
    ambient: broadcast::Sender<String>,
    chat: broadcast::Sender<ChatMessage>,
    db: Option<Arc<Db>>,
    peer: SocketAddr,
) -> io::Result<()> {
    let (read_half, mut writer) = socket.into_split();
    let mut reader = BufReader::new(read_half);
    let mut ambient = ambient.subscribe();
    let mut chat_rx = chat.subscribe();

    wire::send(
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
        let Some(line) = wire::read_line(&mut reader).await? else {
            return Ok(());
        };
        // Sin controles ni ANSI: el nombre acaba en la crónica de todos.
        let name = crate::util::clean(&line, crate::util::NAME_MAX);
        if name.is_empty() {
            wire::send(
                &mut writer,
                "Ese nombre no vale: elige uno con letras, aventurero.",
            )
            .await?;
            continue;
        }
        let taken = { world::lock(&world).social.online(&name) };
        if taken {
            wire::send(
                &mut writer,
                "Ese nombre ya está en el reino. Elige otro, aventurero.",
            )
            .await?;
            continue;
        }
        break name;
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
    if let Some(db) = &db {
        match db.profile(&name) {
            Ok(Some(profile)) => {
                player.set_profile(profile.level, profile.kills, profile.gold);
                player.inventory = profile.inventory;
                // Si la sala sigue existiendo, se retoma donde lo dejó.
                let known = { world::lock(&world).room(&profile.room).is_some() };
                if known {
                    player.room = profile.room;
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("SQLite: no se pudo leer el perfil de {name}: {e}"),
        }
    }
    {
        let mut world = world::lock(&world);
        world.social.sync(&player);
    }
    // Pase lo que pase (salida, muerte o un corte de red), la sesión
    // deja el reino limpio y guarda el perfil.
    let _guard = SessionGuard::new(
        Arc::clone(&world),
        chat.clone(),
        db.clone(),
        name.clone(),
        peer,
    );

    let mut rng = Rng::new();

    wire::send(
        &mut writer,
        &format!(
            "Bienvenido al reino de {kingdom}, {name}. Es de {period} ({clock}) y el cielo \
             está {weather}.\nEscribe «ayuda». Para hablar: «decir <mensaje>» o «gritar \
             <mensaje>». Para ver quién anda por aquí: «quien».\nTratos: «dar <objeto> a \
             <nombre>», «vender <objeto> a <nombre> [por <precio>]» y \
             «comprar <objeto> de <nombre> [por <precio>]»."
        ),
    )
    .await?;

    if let Some(db) = &db {
        match db.recent_chat(&start, 6) {
            Ok(lines) if !lines.is_empty() => {
                wire::send(&mut writer, "Ecos recientes de la sala:").await?;
                for line in lines {
                    wire::send(&mut writer, &format!("  {line}")).await?;
                }
            }
            Ok(_) => {}
            Err(e) => eprintln!("SQLite: no se pudo leer el chat: {e}"),
        }
    }

    // Primera mirada a la sala de inicio.
    {
        let mut world = world::lock(&world);
        world.social.apply(&mut player);
    }
    let (p, r, _, lines, _) =
        execute(Arc::clone(&world), player, rng, "mirar".into(), Vec::new()).await?;
    player = p;
    rng = r;
    {
        let mut world = world::lock(&world);
        world.social.sync(&player);
    }
    wire::write_lines(&mut writer, &lines).await?;
    write_room_art(&mut writer, &world, &player.room).await?;

    fanout::announce(&world, &format!("▸ {name} entra en el reino."));
    fanout::publish(&world, &chat, &db);

    loop {
        writer.write_all(b"\r\n> ").await?;
        writer.flush().await?;

        let line = tokio::select! {
            line = wire::read_line(&mut reader) => line?,
            event = ambient.recv() => {
                match event {
                    Ok(text) => {
                        wire::send(&mut writer, &format!("[mundo] {text}")).await?;
                        continue;
                    }
                    // Emisor cerrado: se deja de escuchar sin girar en vacío.
                    Err(_) => {
                        tokio::time::sleep(Duration::from_millis(200)).await;
                        continue;
                    }
                }
            }
            message = chat_rx.recv() => {
                match message {
                    Ok(message) => {
                        if fanout::relevant(&message, &name, &player.room) {
                            wire::send(&mut writer, &fanout::chat_line(&message)).await?;
                        }
                        continue;
                    }
                    Err(_) => {
                        tokio::time::sleep(Duration::from_millis(200)).await;
                        continue;
                    }
                }
            }
        };

        let Some(line) = line else {
            break;
        };
        // Protocolo interno del cliente TUI: entrar por el portal del reino
        // y pedir una foto para pintar mapa y estado de esta simulación.
        if line.trim() == "__portal" {
            let portal = { world::lock(&world).portal().to_string() };
            if !portal.is_empty() {
                player.room = portal;
            }
            {
                let mut world = world::lock(&world);
                world.social.sync(&player);
            }
            let (p, r, _, lines, _) =
                execute(Arc::clone(&world), player, rng, "mirar".into(), Vec::new()).await?;
            player = p;
            rng = r;
            wire::write_lines(&mut writer, &lines).await?;
            snapshot::send(&mut writer, &world, &player).await?;
            continue;
        }
        if line.trim() == "__estado" {
            snapshot::send(&mut writer, &world, &player).await?;
            continue;
        }
        let Some((verb, args)) = command::parse(&line) else {
            continue;
        };

        let show_art = art::is_view_command(&verb);
        {
            let mut world = world::lock(&world);
            world.social.apply(&mut player);
        }
        // Un golpe de PvP puede haber acabado con el aventurero mientras
        // esperaba su turno: se resolve antes de ejecutar nada.
        if player.is_dead() {
            let killer = {
                let world = world::lock(&world);
                world
                    .social
                    .presence(&name)
                    .and_then(|p| p.slain_by.clone())
            };
            let text = match killer {
                Some(killer) => {
                    format!("{killer} te ha vencido. Caes rendido… tu aventura ha terminado.")
                }
                None => "Caes rendido… tu aventura ha terminado.".to_string(),
            };
            wire::send(&mut writer, &text).await?;
            break;
        }
        let (p, r, outcome, lines, won) =
            execute(Arc::clone(&world), player, rng, verb, args).await?;
        player = p;
        rng = r;
        {
            let mut world = world::lock(&world);
            world.social.sync(&player);
        }
        wire::write_lines(&mut writer, &lines).await?;
        if show_art {
            write_room_art(&mut writer, &world, &player.room).await?;
        }
        fanout::publish(&world, &chat, &db);

        if outcome == Outcome::Quit {
            break;
        }
        if player.is_dead() {
            wire::send(&mut writer, "Caes rendido… tu aventura ha terminado.").await?;
            break;
        }
        if won {
            wire::send(
                &mut writer,
                "¡Has recuperado el tesoro! El reino recordará tu nombre.",
            )
            .await?;
            break;
        }
    }

    Ok(())
}
