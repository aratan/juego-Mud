//! Banda sonora del splash y de la partida.

use std::{
    fs::File,
    io::{self, BufReader},
    path::{Path, PathBuf},
};

use rodio::{cpal, cpal::traits::HostTrait};

/// Volumen por defecto de la música (0.0–1.0).
const DEFAULT_VOLUME: f32 = 0.7;

/// Reproductor de la banda sonora. Mantiene vivo el dispositivo de salida
/// y el reproductor mientras dure la partida.
pub struct AudioPlayer {
    _device: rodio::MixerDeviceSink,
    _player: rodio::Player,
}

impl AudioPlayer {
    /// Reproduce un MP3 en bucle. Si no hay dispositivo de audio devuelve
    /// error y el juego sigue sin música.
    pub fn play_looped<P: AsRef<Path>>(path: P) -> Result<Self, Box<dyn std::error::Error>> {
        let mut device = open_sink()?;
        device.log_on_drop(false);
        let file = File::open(path)?;
        let source = rodio::Decoder::new_looped(BufReader::new(file))?;
        let player = rodio::Player::connect_new(device.mixer());
        player.append(source);
        player.set_volume(volume_from_env());
        Ok(Self {
            _device: device,
            _player: player,
        })
    }
}

/// Abre el dispositivo de salida. Con `MUD_AUDIO_DEV` elige el primer
/// dispositivo cuyo nombre contenga ese texto (útil cuando el altavoz
/// por defecto no es donde se escucha); si no, usa el del sistema.
fn open_sink() -> Result<rodio::MixerDeviceSink, Box<dyn std::error::Error>> {
    let Ok(wanted) = std::env::var("MUD_AUDIO_DEV") else {
        return Ok(rodio::DeviceSinkBuilder::open_default_sink()?);
    };
    let wanted = wanted.trim().to_lowercase();
    let host = cpal::default_host();
    let devices: Vec<(cpal::Device, String)> = host
        .output_devices()?
        .map(|d| (d.clone(), d.to_string()))
        .collect();

    let names = devices
        .iter()
        .map(|(_, name)| name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let device = devices
        .iter()
        .find(|(_, name)| name.to_lowercase().contains(&wanted))
        .map(|(device, _)| device.clone())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("ningún dispositivo coincide con «{wanted}»; disponibles: {names}"),
            )
        })?;

    Ok(rodio::DeviceSinkBuilder::from_device(device)?.open_stream()?)
}

/// Volumen de la música: `MUD_VOLUME` (0.0–1.0) o el valor por defecto.
fn volume_from_env() -> f32 {
    std::env::var("MUD_VOLUME")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(DEFAULT_VOLUME)
        .clamp(0.0, 1.0)
}

/// Arranca la banda sonora si se encuentra el archivo y hay salida de
/// audio. Si algo falla lo avisa por `stderr` en vez de callar, para
/// poder diagnosticar por qué no suena nada.
pub(super) fn start_soundtrack() -> Option<AudioPlayer> {
    let Some(path) = soundtrack_path() else {
        eprintln!(
            "Sin música: no se encontró inicio.mp3 (define MUD_MUSIC con la ruta del archivo)."
        );
        return None;
    };
    match AudioPlayer::play_looped(&path) {
        Ok(audio) => Some(audio),
        Err(e) => {
            eprintln!("Sin música ({}): {e}", path.display());
            None
        }
    }
}

/// Busca la banda sonora en `MUD_MUSIC` o en el árbol del proyecto.
pub(super) fn soundtrack_path() -> Option<PathBuf> {
    if let Ok(custom) = std::env::var("MUD_MUSIC") {
        let path = PathBuf::from(custom);
        if path.exists() {
            return Some(path);
        }
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    [
        PathBuf::from("src/music/inicio.mp3"),
        PathBuf::from("music/inicio.mp3"),
        manifest.join("src/music/inicio.mp3"),
        manifest.join("music/inicio.mp3"),
    ]
    .into_iter()
    .find(|p| p.exists())
}
