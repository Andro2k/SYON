use std::{
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    thread,
    time::Duration,
};

use rodio::cpal::traits::{DeviceTrait as _, HostTrait as _};
use rodio::{Decoder, DeviceSinkBuilder, DeviceSinkError, MixerDeviceSink, Player, cpal};
use syon_app::{AudioClip, AudioPlayer, OutputSelection, PlayError, PlayFuture, TtsAudioSettings};
use tokio::sync::oneshot;

/// Cada cuánto el hilo de audio mira si terminó el sonido o si hay que cortarlo.
const POLL_INTERVAL: Duration = Duration::from_millis(25);
/// Espera final antes de cerrar el dispositivo: `rodio` da la cola por vacía cuando ya entregó
/// las últimas muestras, pero el dispositivo aún puede tener audio en su búfer. Por confirmar al
/// oírlo en Windows y en Linux.
const TAIL: Duration = Duration::from_millis(150);

/// Reproductor de WAV sobre el dispositivo de salida por defecto.
///
/// El volumen se lee de su [`VoiceVolume`] al empezar cada frase. Cada llamada a [`AudioPlayer::play`] abre el
/// dispositivo, suena el archivo entero y lo cierra, así que no mantiene el equipo de audio
/// ocupado entre frases. Sin dispositivo da [`PlayError::NoDevice`]; nunca entra en pánico.
#[derive(Debug, Clone)]
pub struct RodioPlayer {
    volume: VoiceVolume,
    output: OutputSelection,
}

/// Volumen de la voz que se puede cambiar sin crear de nuevo el reproductor ni recargar el motor.
/// Los clones comparten el valor.
#[derive(Debug, Clone)]
pub struct VoiceVolume(Arc<AtomicU32>);

impl VoiceVolume {
    /// Parte del volumen de `[tts.audio]`.
    pub fn new(settings: &TtsAudioSettings) -> Self {
        Self(Arc::new(AtomicU32::new(
            clamp_volume(settings.volume).to_bits(),
        )))
    }

    /// Cambia el volumen de las frases siguientes.
    pub fn set(&self, settings: &TtsAudioSettings) {
        self.0
            .store(clamp_volume(settings.volume).to_bits(), Ordering::Relaxed);
    }

    fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
}

impl RodioPlayer {
    /// Crea el reproductor con el volumen compartido. No toca el dispositivo.
    pub fn new(volume: &VoiceVolume, output: &OutputSelection) -> Self {
        Self {
            volume: volume.clone(),
            output: output.clone(),
        }
    }
}

impl AudioPlayer for RodioPlayer {
    /// Suena el WAV en un hilo propio, sin bloquear el runtime, y vuelve cuando termina. Si el
    /// futuro se suelta antes (por ejemplo al parar la voz), el hilo corta el sonido.
    fn play<'a>(&'a self, clip: &'a AudioClip) -> PlayFuture<'a> {
        let path = clip.path.clone();
        let volume = self.volume.get();
        let device = self.output.get();
        Box::pin(async move { play_on_thread(path, volume, device).await })
    }
}

/// Avisa al hilo de audio de que ya nadie espera su resultado.
struct CancelOnDrop(Arc<AtomicBool>);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

async fn play_on_thread(
    path: PathBuf,
    volume: f32,
    device: Option<String>,
) -> Result<(), PlayError> {
    let cancel = Arc::new(AtomicBool::new(false));
    // Si el futuro se suelta mientras espera, la guarda corta el sonido.
    let _guard = CancelOnDrop(Arc::clone(&cancel));
    let (tx, rx) = oneshot::channel();
    let worker_cancel = Arc::clone(&cancel);
    thread::Builder::new()
        .name("syon-audio".to_owned())
        .spawn(move || {
            // Si nadie espera ya, el envío falla y no hay nada que hacer.
            let _ = tx.send(play_blocking(
                &path,
                volume,
                device.as_deref(),
                &worker_cancel,
            ));
        })
        .map_err(|err| PlayError::Failed(format!("no se pudo crear el hilo de audio: {err}")))?;
    rx.await.unwrap_or_else(|_| {
        Err(PlayError::Failed(
            "el hilo de audio terminó sin responder".into(),
        ))
    })
}

/// Decodifica, abre el dispositivo y suena el archivo. El archivo se valida antes de abrir el
/// dispositivo, para que un WAV dañado no dependa de que haya audio.
fn play_blocking(
    path: &Path,
    volume: f32,
    device: Option<&str>,
    cancel: &AtomicBool,
) -> Result<(), PlayError> {
    let source = load(path)?;
    let mut sink = open_sink(device).map_err(device_error)?;
    // Al soltar el dispositivo `rodio` escribe un aviso en la salida de errores, que ensucia la TUI. Aquí se
    // suelta a propósito al terminar de sonar la frase.
    sink.log_on_drop(false);
    let player = Player::connect_new(sink.mixer());
    player.set_volume(volume);
    player.append(source);
    while !player.empty() {
        if cancel.load(Ordering::Relaxed) {
            player.stop();
            return Ok(());
        }
        thread::sleep(POLL_INTERVAL);
    }
    thread::sleep(TAIL);
    Ok(())
}

/// Abre el archivo y lo decodifica como WAV.
/// Nombres de los dispositivos de salida que hay ahora.
#[must_use]
pub fn output_device_names() -> Vec<String> {
    let Ok(devices) = cpal::default_host().output_devices() else {
        return Vec::new();
    };
    let mut names: Vec<String> = devices
        .filter_map(|device| Some(device.description().ok()?.name().to_owned()))
        .collect();
    names.dedup();
    names
}

/// Abre el dispositivo llamado `name`; si no está o no se puede abrir, el predeterminado.
fn open_sink(name: Option<&str>) -> Result<MixerDeviceSink, DeviceSinkError> {
    if let Some(name) = name {
        let chosen = cpal::default_host()
            .output_devices()
            .ok()
            .and_then(|mut devices| {
                devices.find(|device| device.description().is_ok_and(|found| found.name() == name))
            });
        match chosen.map(|device| {
            DeviceSinkBuilder::from_device(device)
                .and_then(|builder| builder.open_sink_or_fallback())
        }) {
            Some(Ok(sink)) => return Ok(sink),
            Some(Err(error)) => log::warn!("audio: no se pudo abrir «{name}»: {error}"),
            None => log::warn!("audio: «{name}» no está conectado; suena en el predeterminado"),
        }
    }
    DeviceSinkBuilder::open_default_sink()
}

fn load(path: &Path) -> Result<Decoder<BufReader<File>>, PlayError> {
    let file = File::open(path).map_err(|_| PlayError::Decode)?;
    Decoder::try_from(file).map_err(|_| PlayError::Decode)
}

/// Traduce el error de `rodio` al del puerto. Que no haya dispositivo, o que no se pueda leer su
/// configuración (lo que da ALSA en un equipo sin tarjeta de sonido), es `NoDevice`; lo demás es
/// `Failed` con un texto propio en español, sin el mensaje de la librería.
fn device_error(err: DeviceSinkError) -> PlayError {
    match err {
        DeviceSinkError::NoDevice
        | DeviceSinkError::DefaultSinkConfigError(_)
        | DeviceSinkError::SupportedConfigsError(_) => PlayError::NoDevice,
        DeviceSinkError::BuildError(_) | DeviceSinkError::PlayError(_) => {
            PlayError::Failed("no se pudo abrir el dispositivo de audio".into())
        }
        DeviceSinkError::UnsupportedSampleFormat => {
            PlayError::Failed("el dispositivo usa un formato de muestra no admitido".into())
        }
    }
}

fn clamp_volume(volume: f32) -> f32 {
    if volume.is_nan() {
        1.0
    } else {
        volume.clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    /// WAV mono de 16 bits y 8 kHz con `samples` muestras de silencio.
    fn silent_wav(samples: u32) -> Vec<u8> {
        let data_len = samples * 2;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
        bytes.extend_from_slice(&1u16.to_le_bytes()); // mono
        bytes.extend_from_slice(&8000u32.to_le_bytes());
        bytes.extend_from_slice(&16000u32.to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        bytes.resize(bytes.len() + data_len as usize, 0);
        bytes
    }

    /// Archivo temporal con un nombre único que se borra al soltarlo.
    struct TempFile(PathBuf);

    impl TempFile {
        fn with(bytes: &[u8]) -> Self {
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("syon-rodio-{}-{n}.wav", std::process::id()));
            std::fs::write(&path, bytes).expect("escribir el archivo de prueba");
            Self(path)
        }
    }

    impl Drop for TempFile {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    #[test]
    fn loads_a_valid_wav() {
        let file = TempFile::with(&silent_wav(800));
        assert!(load(&file.0).is_ok());
    }

    #[test]
    fn rejects_bytes_that_are_not_a_wav() {
        let file = TempFile::with(b"esto no es audio");
        assert_eq!(load(&file.0).err(), Some(PlayError::Decode));
    }

    #[test]
    fn rejects_a_missing_file() {
        let path = std::env::temp_dir().join("syon-rodio-no-existe.wav");
        assert_eq!(load(&path).err(), Some(PlayError::Decode));
    }

    #[tokio::test]
    async fn play_reports_decode_without_opening_the_device() {
        let file = TempFile::with(b"esto no es audio");
        let player = RodioPlayer::new(
            &VoiceVolume::new(&TtsAudioSettings::default()),
            &OutputSelection::default(),
        );
        let clip = AudioClip {
            path: file.0.clone(),
        };
        assert_eq!(player.play(&clip).await, Err(PlayError::Decode));
        // El reproductor no borra el archivo: es de quien lo recibió del motor.
        assert!(file.0.exists());
    }

    #[test]
    fn device_errors_map_to_the_port_errors() {
        assert_eq!(device_error(DeviceSinkError::NoDevice), PlayError::NoDevice);
        assert!(matches!(
            device_error(DeviceSinkError::UnsupportedSampleFormat),
            PlayError::Failed(_)
        ));
    }

    #[test]
    fn volume_is_kept_inside_its_range() {
        assert_eq!(clamp_volume(0.7), 0.7);
        assert_eq!(clamp_volume(-1.0), 0.0);
        assert_eq!(clamp_volume(3.0), 1.0);
        assert_eq!(clamp_volume(f32::NAN), 1.0);
        let player = RodioPlayer::new(
            &VoiceVolume::new(&TtsAudioSettings {
                volume: 0.25,
                ..TtsAudioSettings::default()
            }),
            &OutputSelection::default(),
        );
        assert_eq!(player.volume.get(), 0.25);
    }

    #[test]
    fn dropping_the_waiter_signals_the_audio_thread() {
        let flag = Arc::new(AtomicBool::new(false));
        drop(CancelOnDrop(Arc::clone(&flag)));
        assert!(flag.load(Ordering::Relaxed));
    }
}
