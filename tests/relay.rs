//! Relay real: el servidor solo abre túneles salientes y el cliente entra
//! por el emparejador, nunca por la dirección del MUD.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

struct Process(Child);

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .expect("puerto libre")
        .local_addr()
        .expect("dirección")
        .port()
}

fn spawn(bin: &str, args: &[&str], envs: &[(&str, String)]) -> Process {
    let mut command = Command::new(bin);
    command
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for (key, value) in envs {
        command.env(key, value);
    }
    Process(command.spawn().expect("arranca el proceso"))
}

#[test]
fn un_servidor_sin_puerto_abierto_juega_por_el_relay() {
    let bin = env!("CARGO_BIN_EXE_mud-rs");
    let relay_port = free_port();
    let mud_port = free_port();
    let discovery_port = free_port();
    let relay = format!("127.0.0.1:{relay_port}");
    let db = std::env::temp_dir().join(format!("mud-rs-relay-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&db);

    let _relay = spawn(
        bin,
        &["--emparejamiento"],
        &[("MUD_MATCH_BIND", relay.clone())],
    );
    // La dirección anunciada no existe: la única forma de entrar es el relay.
    let _host = spawn(
        bin,
        &["--servidor"],
        &[
            ("MUD_TCP_ADDR", format!("127.0.0.1:{mud_port}")),
            ("MUD_DB_FILE", db.to_string_lossy().into_owned()),
            ("MUD_DISCOVERY_PORT", discovery_port.to_string()),
            ("MUD_MATCHMAKER", relay.clone()),
            ("MUD_PUBLIC_ADDR", format!("10.255.255.1:{mud_port}")),
        ],
    );

    // El registro y los 4 túneles tardan unos segundos en abrirse.
    std::thread::sleep(Duration::from_secs(5));

    let mut stream = TcpStream::connect(&relay).expect("conecta al relay");
    stream
        .set_read_timeout(Some(Duration::from_secs(4)))
        .expect("timeout");
    stream
        .write_all(
            format!("{{\"tipo\":\"jugar\",\"sala\":\"10.255.255.1:{mud_port}\"}}\n").as_bytes(),
        )
        .expect("pide túnel");
    let mut reader = BufReader::new(stream.try_clone().expect("clona"));
    let mut handshake = String::new();
    reader
        .read_line(&mut handshake)
        .expect("respuesta del relay");
    assert!(
        handshake.contains("listo"),
        "el relay no asignó túnel: {handshake}"
    );

    stream.write_all(b"RelayTest\n").expect("envía nombre");
    let mut welcome = String::new();
    for _ in 0..12 {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        welcome.push_str(&line);
        if welcome.contains("BIENVENIDO A LAS CRÓNICAS") {
            break;
        }
    }
    assert!(
        welcome.contains("BIENVENIDO A LAS CRÓNICAS"),
        "no llegó la bienvenida del MUD: {welcome}"
    );
}
