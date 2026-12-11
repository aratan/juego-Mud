//! Descubrimiento UDP real: dos procesos servidor y un tercero que escucha.

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

struct Simulation {
    child: Child,
    addr: String,
}

impl Drop for Simulation {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn temp_db(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mud-rs-discovery-{}-{tag}.db", std::process::id()))
}

fn spawn_simulation(bin: &str, tcp: u16, discovery: u16, tag: &str) -> Simulation {
    let db = temp_db(tag);
    let _ = std::fs::remove_file(&db);
    let child = Command::new(bin)
        .arg("--servidor")
        .env("MUD_TCP_ADDR", format!("127.0.0.1:{tcp}"))
        .env("MUD_DB_FILE", &db)
        .env("MUD_DISCOVERY_PORT", discovery.to_string())
        .env("MUD_MATCHMAKER", "")
        .env("MUD_REMOTE_ADDR", "")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("arranca la simulación");
    Simulation {
        child,
        addr: format!("127.0.0.1:{tcp}"),
    }
}

#[test]
fn dos_procesos_se_descubren_por_udp() {
    let bin = env!("CARGO_BIN_EXE_mud-rs");
    // Puertos propios de este test para no chocar con otras ejecuciones.
    let base = 26000 + (std::process::id() % 2000) as u16;
    let discovery = base + 2;
    let first = spawn_simulation(bin, base, discovery, "a");
    let second = spawn_simulation(bin, base + 1, discovery, "b");

    // Los latidos salen al arrancar y cada 2 s; el cliente escucha 3 s.
    std::thread::sleep(Duration::from_millis(600));
    let output = Command::new(bin)
        .arg("--descubrir")
        .env("MUD_DISCOVERY_PORT", discovery.to_string())
        .env("MUD_MATCHMAKER", "")
        .output()
        .expect("ejecuta el diagnóstico");
    assert!(output.status.success(), "el diagnóstico terminó mal");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(&first.addr),
        "no se vio la primera simulación: {stdout}"
    );
    assert!(
        stdout.contains(&second.addr),
        "no se vio la segunda simulación: {stdout}"
    );
}
