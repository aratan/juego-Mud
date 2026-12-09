//! Cableado de la IA: personalidades y contexto del mundo (hora y clima)
//! entran en los prompts de los PNJ.
//!
//! Se apoya en un endpoint local compatible con la API de OpenAI
//! (llama.cpp server, LM Studio, …). Si no hay servidor que responda,
//! entran en acción las plantillas `offline_reply` / `offline_chatter`
//! y el juego sigue siendo jugable sin red.

pub mod client;

pub use client::Client;

use crate::player::Player;
use crate::util::Rng;
use crate::world::{Mob, World};

/// Configuración del endpoint de IA (se lee del entorno al arrancar).
#[derive(Debug, Clone)]
pub struct Config {
    /// URL del endpoint `/v1/chat/completions`.
    pub url: String,
    /// Nombre del modelo (algunos servidores lo ignoran).
    pub model: String,
    /// Clave Bearer; `None` si `MUD_AI_KEY` no está definida (se juega sin IA).
    pub api_key: Option<String>,
}

impl Config {
    /// Lee `MUD_AI_URL`, `MUD_AI_MODEL` y `MUD_AI_KEY` del entorno,
    /// con valores por defecto para el llama.cpp server local del proyecto.
    pub fn from_env() -> Self {
        Config {
            url: std::env::var("MUD_AI_URL")
                .unwrap_or_else(|_| "http://127.0.0.1:8083/v1/chat/completions".into()),
            model: std::env::var("MUD_AI_MODEL").unwrap_or_else(|_| "Qwen4-chat".into()),
            api_key: std::env::var("MUD_AI_KEY")
                .ok()
                .map(|key| key.trim().to_string())
                .filter(|key| !key.is_empty()),
        }
    }
}

/// Prompt de sistema: quién es el PNJ y qué contexto vive el mundo
/// (personalidad, hora, clima y situación del reino).
fn npc_system(mob: &Mob, world: &World, player: &Player) -> String {
    format!(
        "Eres {name}, un PNJ del mundo de texto «mud-rs». \
         Personalidad: {personality}. \
         Contexto: es de {period} (reloj del mundo: {clock}) y el cielo está \
         {weather}. Situación: {situation} \
         Responde SIEMPRE en español, en primera persona, con máximo dos \
         frases cortas. No uses markdown ni asteriscos. No reveles que eres \
         un modelo de lenguaje; si te preguntan, contesta en el papel de \
         {name}.",
        name = mob.name,
        personality = mob.personality,
        period = world.clock.period(),
        clock = world.clock,
        weather = world.weather,
        situation = world.situation(player),
    )
}

/// El PNJ responde a lo que le dice el jugador. Devuelve error si el
/// servidor de IA no responde (para que el comando use la plantilla).
pub fn npc_reply(
    client: &Client,
    mob: &Mob,
    world: &World,
    player: &Player,
    words: &str,
) -> Result<String, String> {
    let system = npc_system(mob, world, player);
    let user = if words.is_empty() {
        "Un aventurero se acerca y te saluda. Responde en tu papel.".to_string()
    } else {
        format!(
            "Un aventurero se acerca y te dice: «{}». Responde en tu papel.",
            words
        )
    };
    client.complete(&system, &user)
}

/// Chatter ambiental: dos PNJ de la misma sala interactúan entre ellos.
pub fn chatter(
    client: &Client,
    a: &Mob,
    b: &Mob,
    world: &World,
    player: &Player,
) -> Result<String, String> {
    let system = format!(
        "Eres {name}, PNJ de «mud-rs» con personalidad: {personality}. \
         Es de {period} y el cielo está {weather}. \
         Situación: {situation} \
         Escribe una sola narración breve (máximo 25 palabras) en español, \
         en tercera persona, de cómo interactúas con otro PNJ. No uses \
         diálogos largos ni markdown.",
        name = a.name,
        personality = a.personality,
        period = world.clock.period(),
        weather = world.weather,
        situation = world.situation(player),
    );
    let user = format!(
        "Interactúa brevemente con {other} (personalidad: {other_personality}).",
        other = b.name,
        other_personality = b.personality,
    );
    client.complete(&system, &user)
}

/// Plantillas de respuesta cuando no hay servidor de IA. Los marcadores
/// `{momento}` y `{escena}` se rellenan con reloj y clima.
const OFFLINE_LINES: [&str; 8] = [
    "«Con esta {escena}, ni los santos salen de casa. ¿Qué necesitas?»",
    "«Es de {momento} y yo sigo aquí. El reino pone a prueba la paciencia.»",
    "«Hablas como quien esconde algo. Eso me gusta.»",
    "«{escena}… recuerda que todo en este reino cobra un precio.»",
    "«Poca paciencia me queda hoy. Pregunta y verás.»",
    "«Si buscas problemas, busca más lejos. Si buscas dinero, bienvenido.»",
    "«No sé mucho del mundo, pero el aire cambia y eso ya lo noto.»",
    "«Que los dioses te oigan. Hoy yo no veo más allá de tu frente.»",
];

/// Respuesta sin IA: una línea con sabor, acorde a la hora y el clima.
pub fn offline_reply(rng: &mut Rng, mob: &Mob, world: &World) -> String {
    let _ = mob; // las plantillas no dependen del PNJ; se deja para el día
                 // que cada uno tenga su repertorio.
    let line = rng.pick(&OFFLINE_LINES);
    line.replace("{momento}", world.clock.period())
        .replace("{escena}", world.weather.scenery())
}

/// Frases de interacción entre PNJ (sin IA). `{otro}` se sustituye por
/// el nombre del segundo PNJ.
const OFFLINE_CHATTER: [&str; 6] = [
    "{yo} saluda a {otro} con una inclinación cansada.",
    "{yo} le cuenta a {otro} un chiste que nadie más entiende.",
    "{yo} se queja con {otro} del clima y de la edad.",
    "{yo} murmura a {otro} palabras que no alcanzan a oírse.",
    "{yo} le recomienda a {otro} evitar los caminos de noche.",
    "{yo} y {otro} discuten si el tesoro será de verdad.",
];

/// Interacción entre dos PNJ sin servidor de IA.
pub fn offline_chatter(rng: &mut Rng, a: &Mob, b: &Mob, world: &World) -> String {
    let _ = world;
    rng.pick(&OFFLINE_CHATTER)
        .replace("{yo}", &a.name)
        .replace("{otro}", &b.name)
}
