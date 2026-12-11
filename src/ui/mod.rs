//! Helpers de presentación.
//!
//! Los mensajes ya NO se imprimen directamente: se encolan en un registro
//! global que la TUI drena en cada fotograma. Así los comandos siguen
//! escribiendo con `ui::text(...)` sin conocer la interfaz.
//!
//! El servidor TCP usa `capture` para desviar esos mensajes a cada
//! cliente remoto sin que aparezcan en la crónica local.

use std::cell::RefCell;
use std::sync::{LazyLock, Mutex};

/// Tipo de mensaje, que determina su estilo en la TUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MsgKind {
    /// Texto normal (descripciones, resultados).
    Text,
    /// Acción del jugador o aviso (▸ amarillo).
    Notice,
    /// Algo que va mal (✗ rojo).
    Error,
    /// Éxito o botín (✓ verde).
    Success,
    /// Nombre destacado (mobs, ítems).
    Highlight,
    /// Detalle tenue (salidas, notas).
    Dim,
    /// Cabecera de sala (══ nombre ══).
    Room,
    /// Alguien que ya te atacó antes (rojo y negrita).
    Threat,
}

/// Una entrada del registro de mensajes.
#[derive(Debug, Clone)]
pub struct LogEntry {
    pub kind: MsgKind,
    pub text: String,
}

/// Registro global de mensajes pendientes de mostrar.
static LOG: LazyLock<Mutex<Vec<LogEntry>>> = LazyLock::new(|| Mutex::new(Vec::new()));

// Buzón local del hilo: cuando el servidor TCP ejecuta un comando en
// nombre de un jugador remoto, los mensajes deben volver a ese cliente
// y no a la crónica de la TUI.
thread_local! {
    static CAPTURE: RefCell<Option<Vec<LogEntry>>> = const { RefCell::new(None) };
}

fn push(kind: MsgKind, msg: &str) {
    let entry = LogEntry {
        kind,
        text: msg.to_string(),
    };

    let captured = CAPTURE.with(|cell| match cell.borrow_mut().as_mut() {
        Some(buf) => {
            buf.push(entry.clone());
            true
        }
        None => false,
    });
    if captured {
        return;
    }

    if let Ok(mut log) = LOG.lock() {
        log.push(entry);
    }
}

/// Ejecuta `f` capturando los mensajes que emita este hilo y devuelve
/// el resultado junto a las líneas capturadas. El resto de hilos (la
/// TUI) sigue viendo su propio registro.
pub fn capture<T>(f: impl FnOnce() -> T) -> (T, Vec<LogEntry>) {
    let previous = CAPTURE.with(|cell| cell.borrow_mut().replace(Vec::new()));
    let result = f();
    let lines = CAPTURE
        .with(|cell| cell.borrow_mut().take())
        .unwrap_or_default();
    CAPTURE.with(|cell| *cell.borrow_mut() = previous);
    (result, lines)
}

/// Texto normal.
pub fn text(msg: &str) {
    push(MsgKind::Text, msg);
}

/// Aviso o acción del jugador (▸ amarillo).
pub fn notice(msg: &str) {
    push(MsgKind::Notice, &format!("▸ {msg}"));
}

/// Algo que va mal (✗ rojo).
pub fn error(msg: &str) {
    push(MsgKind::Error, &format!("✗ {msg}"));
}

/// Éxito o botín (✓ verde).
pub fn success(msg: &str) {
    push(MsgKind::Success, &format!("✓ {msg}"));
}

/// Nombre destacado (mobs, ítems).
pub fn highlight(msg: &str) {
    push(MsgKind::Highlight, msg);
}

/// Texto tenue (detalles, notas al pie).
pub fn dim(msg: &str) {
    push(MsgKind::Dim, msg);
}

/// Alguien peligroso para ti: ya te atacó antes.
pub fn threat(msg: &str) {
    push(MsgKind::Threat, msg);
}

/// Cabecera de sala, en negrita y cian.
pub fn room_title(name: &str) {
    push(MsgKind::Room, &format!("══ {name} ══"));
}

/// Mensaje de bienvenida al iniciar la partida.
pub fn banner(kingdom: &str) {
    push(MsgKind::Room, &format!("mud-rs — El reino de {}", kingdom));
    push(
        MsgKind::Dim,
        "Un MUD con TUI en Rust. Escribe «ayuda» para ver los comandos.",
    );
}

/// Vacía el registro global y devuelve los mensajes acumulados.
/// Lo llama la TUI en cada fotograma.
pub fn drain_log() -> Vec<LogEntry> {
    let mut log = LOG.lock().unwrap_or_else(|e| e.into_inner());
    std::mem::take(&mut *log)
}
