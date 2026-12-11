//! Selector real de la TUI: se entra al portal, se escribe un filtro y se
//! comprueba lo que pinta la terminal. Usa `script` para tener un PTY.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .expect("puerto libre")
        .local_addr()
        .expect("dirección")
        .port()
}

fn has_script() -> bool {
    Command::new("script")
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

struct Guide {
    stream: TcpStream,
}

impl Guide {
    fn connect(port: u16) -> Option<Guide> {
        for _ in 0..40 {
            if let Ok(stream) = TcpStream::connect(("127.0.0.1", port)) {
                stream
                    .set_read_timeout(Some(Duration::from_millis(350)))
                    .ok()?;
                return Some(Guide { stream });
            }
            std::thread::sleep(Duration::from_millis(150));
        }
        None
    }

    fn command(&mut self, line: &str) -> String {
        if self
            .stream
            .write_all(format!("{line}\n").as_bytes())
            .is_err()
        {
            return String::new();
        }
        std::thread::sleep(Duration::from_millis(260));
        let mut out = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            match self.stream.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => out.extend_from_slice(&buf[..n]),
                Err(_) => break,
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    }

    fn room(&mut self) -> String {
        let text = self.command("mirar");
        text.lines()
            .find_map(|line| {
                let start = line.find("══")? + "══".len();
                let end = line[start..].find("══")? + start;
                Some(line[start..end].trim().to_string())
            })
            .unwrap_or_default()
    }

    fn exits(&mut self) -> Vec<String> {
        let text = self.command("mirar");
        let Some(line) = text.lines().find(|line| line.contains("Salidas:")) else {
            return Vec::new();
        };
        line.split_once("Salidas:")
            .map(|(_, rest)| {
                rest.split(',')
                    .map(|dir| dir.trim().to_lowercase())
                    .filter(|dir| !dir.is_empty() && !dir.contains("ninguna"))
                    .collect()
            })
            .unwrap_or_default()
    }
}

fn opposite(dir: &str) -> &str {
    match dir {
        "norte" => "sur",
        "sur" => "norte",
        "este" => "oeste",
        "oeste" => "este",
        _ => dir,
    }
}

fn path_to_portal(guide: &mut Guide) -> Option<Vec<String>> {
    fn dfs(
        guide: &mut Guide,
        path: &mut Vec<String>,
        seen: &mut Vec<String>,
        found: &mut Option<Vec<String>>,
    ) {
        let room = guide.room();
        if room.is_empty() || seen.contains(&room) {
            return;
        }
        seen.push(room.clone());
        if room.contains("Portal del Reino") {
            *found = Some(path.clone());
            return;
        }
        for dir in guide.exits() {
            if found.is_some() {
                return;
            }
            let next = guide.command(&format!("ir {dir}"));
            if !next.trim().is_empty() {
                path.push(dir.clone());
                dfs(guide, path, seen, found);
                if found.is_some() {
                    return;
                }
                path.pop();
                guide.command(&format!("ir {}", opposite(&dir)));
            }
        }
    }

    let mut found = None;
    dfs(guide, &mut Vec::new(), &mut Vec::new(), &mut found);
    found
}

/// Quita secuencias ANSI: ratatui mueve el cursor entre spans del filtro.
fn strip_ansi(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            for next in chars.by_ref() {
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
        } else if !c.is_control() {
            out.push(c);
        }
    }
    out
}

#[test]
fn el_selector_filtra_con_el_teclado() {
    if !has_script() {
        eprintln!("sin `script`: se omite la prueba de TUI");
        return;
    }
    let bin = env!("CARGO_BIN_EXE_mud-rs");
    let port = free_port();
    let discovery = free_port();
    let db = std::env::temp_dir().join(format!("mud-rs-tui-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&db);

    let mut child: Child = Command::new("script")
        .arg("-qec")
        .arg(format!("stty rows 40 cols 120; '{bin}'"))
        .arg("/dev/null")
        .env("MUD_TCP_ADDR", format!("127.0.0.1:{port}"))
        .env("MUD_DB_FILE", &db)
        .env("MUD_SPLASH_SECS", "0")
        .env("MUD_DISCOVERY_PORT", discovery.to_string())
        .env("MUD_MATCHMAKER", "")
        .env("MUD_REMOTE_ADDR", "")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("arranca la TUI en un PTY");

    let output = Arc::new(Mutex::new(Vec::<u8>::new()));
    let sink = Arc::clone(&output);
    let mut stdout = child.stdout.take().expect("stdout");
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        while let Ok(n) = stdout.read(&mut buf) {
            if n == 0 {
                break;
            }
            sink.lock().expect("buffer").extend_from_slice(&buf[..n]);
        }
    });

    // El menú inicial pide «Nueva partida»: Intro arranca la partida y el servidor.
    let mut stdin = child.stdin.take().expect("stdin");
    std::thread::sleep(Duration::from_millis(700));
    stdin.write_all(b"\r").ok();
    stdin.flush().ok();
    std::thread::sleep(Duration::from_millis(700));
    stdin.write_all(b"\r").ok();
    stdin.flush().ok();
    std::thread::sleep(Duration::from_millis(1200));

    let mut guide = Guide::connect(port).expect("servidor de la TUI");
    std::thread::sleep(Duration::from_millis(400));
    guide.command("GuiaTui");
    let path = path_to_portal(&mut guide).expect("camino al portal");

    for dir in &path {
        stdin
            .write_all(format!("ir {dir}\r").as_bytes())
            .expect("tecla");
        stdin.flush().ok();
        std::thread::sleep(Duration::from_millis(750));
    }
    // Filtro que no coincide con esta única simulación.
    stdin.write_all(b"9+").expect("filtro");
    stdin.flush().ok();
    std::thread::sleep(Duration::from_millis(900));

    let raw = String::from_utf8_lossy(&output.lock().expect("buffer")).into_owned();
    let screen = strip_ansi(&raw);
    stdin.write_all(b"\x03").ok();
    stdin.flush().ok();
    std::thread::sleep(Duration::from_millis(400));
    let _ = child.kill();
    let _ = child.wait();

    assert!(
        screen.contains("Filtro: 9"),
        "no se pintó el filtro (camino {path:?}); pantalla:\n{}",
        &screen[screen.len().saturating_sub(1500)..]
    );
    assert!(
        screen.contains("Ninguna simulación coincide"),
        "el filtro no vació la lista; pantalla:\n{}",
        &screen[screen.len().saturating_sub(1500)..]
    );
}
