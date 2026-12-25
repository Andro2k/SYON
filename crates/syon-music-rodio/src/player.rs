use std::{
    fmt,
    io::Cursor,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::Duration,
};

use rodio::cpal::traits::{DeviceTrait as _, HostTrait as _};
use rodio::{Decoder, DeviceSinkBuilder, DeviceSinkError, MixerDeviceSink, Player, cpal};
use syon_app::{
    MAX_VOLUME, MusicPlayFuture, MusicPlayer, MusicPlayerError, OutputSelection, TrackAudio,
};
use tokio::sync::oneshot;

/// Cada cuánto el hilo de audio mira si terminó la pista o si hay que cortarla.
const POLL_INTERVAL: Duration = Duration::from_millis(25);
/// Espera final antes de cerrar el dispositivo: `rodio` da la cola por vacía cuando ya entregó las
/// últimas muestras, pero el dispositivo aún puede tener audio en su búfer. Por confirmar al oírlo
/// en Windows y en Linux, como en la voz.
const TAIL: Duration = Duration::from_millis(150);

/// El audio decodificado de una pista que está en memoria.
type Source = Decoder<Cursor<Arc<[u8]>>>;

/// Reproductor de música sobre el dispositivo de salida por defecto.
///
/// Cada pista abre el dispositivo, suena entera y lo cierra, como el reproductor de la voz. Decodifica
/// desde memoria: sin archivos, ni temporales. Sin dispositivo da [`MusicPlayerError::NoDevice`]; nunca
/// entra en pánico. Es seguro llamar a sus controles desde otro hilo mientras suena una pista.
#[derive(Default)]
pub struct RodioMusicPlayer {
    shared: Arc<Shared>,
    output: OutputSelection,
}

impl RodioMusicPlayer {
    /// Crea el reproductor. No toca el dispositivo.
    pub fn new() -> Self {
        Self::default()
    }

    /// Suena en el dispositivo de `output`; un cambio vale desde la pista siguiente.
    #[must_use]
    pub fn with_output(output: OutputSelection) -> Self {
        Self {
            output,
            ..Self::default()
        }
    }
}

impl fmt::Debug for RodioMusicPlayer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RodioMusicPlayer").finish_non_exhaustive()
    }
}

/// Lo que comparten el futuro de una pista, su hilo de audio y los controles.
#[derive(Default)]
struct Shared {
    /// La pista que suena, si suena alguna.
    active: Mutex<Option<Active>>,
    /// Siguiente número de pista, para saber a quién pertenece cada `Player` registrado.
    next_token: AtomicU64,
}

struct Active {
    token: u64,
    player: Arc<Player>,
}

impl Shared {
    fn set_active(&self, token: u64, player: Arc<Player>) {
        *self.lock() = Some(Active { token, player });
    }

    /// Quita la pista del registro solo si sigue siendo la de ese número.
    fn clear_active(&self, token: u64) {
        let mut active = self.lock();
        if active.as_ref().is_some_and(|a| a.token == token) {
            *active = None;
        }
    }

    /// Corta la pista de ese número si todavía suena.
    fn stop(&self, token: u64) {
        if let Some(active) = self.lock().as_ref().filter(|a| a.token == token) {
            active.player.stop();
        }
    }

    /// Ejecuta `action` sobre la pista que suena. Un cerrojo envenenado no impide controlarla.
    fn with_active<T>(&self, action: impl FnOnce(&Player) -> T) -> Option<T> {
        self.lock().as_ref().map(|active| action(&active.player))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Active>> {
        self.active.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl MusicPlayer for RodioMusicPlayer {
    /// Suena la pista en un hilo propio, sin bloquear el runtime, y vuelve cuando termina. Si el
    /// futuro se suelta antes (al saltar la pista, por ejemplo), la pista se corta al instante.
    fn play<'a>(&'a self, audio: &'a TrackAudio, volume: u8) -> MusicPlayFuture<'a> {
        let bytes = audio.shared_bytes();
        let shared = Arc::clone(&self.shared);
        let device = self.output.get();
        Box::pin(async move { play_on_thread(shared, bytes, volume, device).await })
    }

    fn pause(&self) {
        self.shared.with_active(Player::pause);
    }

    fn resume(&self) {
        self.shared.with_active(Player::play);
    }

    fn set_volume(&self, volume: u8) {
        self.shared
            .with_active(|player| player.set_volume(volume_to_gain(volume)));
    }

    fn position(&self) -> Option<Duration> {
        self.shared.with_active(Player::get_pos)
    }

    fn is_paused(&self) -> bool {
        self.shared.with_active(Player::is_paused).unwrap_or(false)
    }
}

/// Al soltarse, corta la pista y avisa al hilo de audio de que ya nadie espera su resultado.
struct StopOnDrop {
    shared: Arc<Shared>,
    token: u64,
    cancel: Arc<AtomicBool>,
}

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.shared.stop(self.token);
    }
}

async fn play_on_thread(
    shared: Arc<Shared>,
    bytes: Arc<[u8]>,
    volume: u8,
    device: Option<String>,
) -> Result<(), MusicPlayerError> {
    let token = shared.next_token.fetch_add(1, Ordering::Relaxed);
    let cancel = Arc::new(AtomicBool::new(false));
    // Si el futuro se suelta mientras espera, la guarda corta la pista.
    let _guard = StopOnDrop {
        shared: Arc::clone(&shared),
        token,
        cancel: Arc::clone(&cancel),
    };
    let (tx, rx) = oneshot::channel();
    thread::Builder::new()
        .name("syon-music".to_owned())
        .spawn(move || {
            // Si nadie espera ya, el envío falla y no hay nada que hacer.
            let _ = tx.send(play_blocking(
                &shared,
                &bytes,
                volume,
                device.as_deref(),
                token,
                &cancel,
            ));
        })
        .map_err(|err| {
            MusicPlayerError::Failed(format!("no se pudo crear el hilo de audio: {err}"))
        })?;
    rx.await.unwrap_or_else(|_| {
        Err(MusicPlayerError::Failed(
            "el hilo de audio terminó sin responder".into(),
        ))
    })
}

/// Decodifica, abre el dispositivo y suena la pista. Se decodifica antes de abrir el dispositivo para
/// que un audio que no se entiende no dependa de que haya salida de sonido.
fn play_blocking(
    shared: &Shared,
    bytes: &Arc<[u8]>,
    volume: u8,
    device: Option<&str>,
    token: u64,
    cancel: &AtomicBool,
) -> Result<(), MusicPlayerError> {
    let source = decode(bytes)?;
    let mut sink = open_sink(device).map_err(device_error)?;
    // Al soltar el dispositivo `rodio` escribe un aviso en la salida de errores, que ensucia la TUI. Aquí se
    // suelta a propósito al terminar la pista.
    sink.log_on_drop(false);
    let player = Arc::new(Player::connect_new(sink.mixer()));
    player.set_volume(volume_to_gain(volume));
    player.append(source);
    shared.set_active(token, Arc::clone(&player));
    let mut cancelled = false;
    while !player.empty() {
        if cancel.load(Ordering::Relaxed) {
            player.stop();
            cancelled = true;
            break;
        }
        thread::sleep(POLL_INTERVAL);
    }
    if !cancelled {
        thread::sleep(TAIL);
    }
    shared.clear_active(token);
    Ok(())
}

/// Decodifica el audio desde memoria. Los bytes se leen con un `Cursor`, así que no hay ni archivo ni
/// copia.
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

fn decode(bytes: &Arc<[u8]>) -> Result<Source, MusicPlayerError> {
    if bytes.is_empty() {
        return Err(MusicPlayerError::Decode);
    }
    Decoder::try_from(Cursor::new(Arc::clone(bytes))).map_err(|_| MusicPlayerError::Decode)
}

/// Traduce el error de `rodio` al del puerto. Que no haya dispositivo, o que no se pueda leer su
/// configuración (lo que da ALSA en un equipo sin tarjeta de sonido), es `NoDevice`; lo demás es
/// `Failed` con un texto propio en español, sin el mensaje de la librería.
fn device_error(err: DeviceSinkError) -> MusicPlayerError {
    match err {
        DeviceSinkError::NoDevice
        | DeviceSinkError::DefaultSinkConfigError(_)
        | DeviceSinkError::SupportedConfigsError(_) => MusicPlayerError::NoDevice,
        DeviceSinkError::BuildError(_) | DeviceSinkError::PlayError(_) => {
            MusicPlayerError::Failed("no se pudo abrir el dispositivo de audio".into())
        }
        DeviceSinkError::UnsupportedSampleFormat => {
            MusicPlayerError::Failed("el dispositivo usa un formato de muestra no admitido".into())
        }
    }
}

/// Pasa un volumen de 0 a 100 a la ganancia de `rodio`, de 0.0 a 1.0; lo que pase de 100 vale 100.
fn volume_to_gain(volume: u8) -> f32 {
    f32::from(volume.min(MAX_VOLUME)) / f32::from(MAX_VOLUME)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{AAC_DASH_HEX, AAC_MP4_HEX, decode_hex};
    use rodio::Source as _;

    fn audio(hex: &str) -> Arc<[u8]> {
        decode_hex(hex).into()
    }

    // --- decodificación ---

    #[test]
    fn el_aac_en_mp4_normal_y_en_mp4_fragmentado_se_decodifica_desde_memoria() {
        for (nombre, hex) in [("normal", AAC_MP4_HEX), ("fragmentado", AAC_DASH_HEX)] {
            let source = decode(&audio(hex)).unwrap_or_else(|e| panic!("{nombre}: {e}"));
            assert_eq!(source.channels().get(), 1, "{nombre}");
            assert_eq!(source.sample_rate().get(), 22_050, "{nombre}");
            let muestras = source.count();
            let segundos = muestras as f64 / 22_050.0;
            assert!((0.3..0.5).contains(&segundos), "{nombre}: {segundos} s");
        }
    }

    #[test]
    fn un_audio_que_no_se_entiende_se_rechaza_como_decode() {
        let casos: [(&str, Vec<u8>); 4] = [
            ("vacío", vec![]),
            (
                "ruido",
                vec![0x13, 0x37, 0xAB, 0xCD, 0x00, 0x01, 0x02, 0x03],
            ),
            // Cabecera de EBML (WebM u Opus de YouTube), que no se admite.
            (
                "webm",
                vec![0x1A, 0x45, 0xDF, 0xA3, 0x9F, 0x42, 0x86, 0x81, 0x01],
            ),
            ("texto", b"esto no es un archivo de audio".to_vec()),
        ];
        for (nombre, bytes) in casos {
            let bytes: Arc<[u8]> = bytes.into();
            assert!(
                matches!(decode(&bytes), Err(MusicPlayerError::Decode)),
                "{nombre}"
            );
        }
    }

    #[test]
    fn un_mp4_cortado_a_la_mitad_no_entra_en_panico() {
        let completo = decode_hex(AAC_MP4_HEX);
        for corte in [4, 12, 40, completo.len() / 2, completo.len() - 1] {
            let cortado: Arc<[u8]> = completo[..corte].to_vec().into();
            // Puede no abrir o abrir y dar menos audio; lo que importa es que no falle por pánico.
            if let Ok(source) = decode(&cortado) {
                let _ = source.count();
            }
        }
    }

    // --- reproducción ---

    #[tokio::test]
    async fn un_audio_que_no_se_entiende_da_decode_sin_necesitar_dispositivo() {
        let player = RodioMusicPlayer::new();
        let audio = TrackAudio::new(b"no es audio".to_vec());
        assert_eq!(player.play(&audio, 50).await, Err(MusicPlayerError::Decode));
        assert_eq!(
            player.play(&TrackAudio::new(Vec::new()), 50).await,
            Err(MusicPlayerError::Decode)
        );
    }

    #[tokio::test]
    async fn una_pista_valida_suena_en_silencio_o_dice_que_no_hay_dispositivo() {
        let player = RodioMusicPlayer::new();
        let audio = TrackAudio::new(decode_hex(AAC_DASH_HEX));
        // Volumen 0: en un equipo con salida de audio no se oye nada.
        let resultado = player.play(&audio, 0).await;
        assert!(
            matches!(
                resultado,
                Ok(()) | Err(MusicPlayerError::NoDevice | MusicPlayerError::Failed(_))
            ),
            "{resultado:?}"
        );
        // Terminada la pista, no queda nada registrado.
        assert_eq!(player.position(), None);
        assert!(!player.is_paused());
    }

    // --- controles ---

    #[test]
    fn sin_pista_los_controles_no_hacen_nada_y_no_hay_posicion() {
        let player = RodioMusicPlayer::new();
        player.pause();
        player.resume();
        player.set_volume(30);
        assert_eq!(player.position(), None);
        assert!(!player.is_paused());
    }

    #[test]
    fn el_volumen_se_pasa_a_ganancia_y_lo_que_pasa_de_cien_vale_cien() {
        assert!(volume_to_gain(0).abs() < f32::EPSILON);
        assert!((volume_to_gain(50) - 0.5).abs() < f32::EPSILON);
        assert!((volume_to_gain(100) - 1.0).abs() < f32::EPSILON);
        assert!((volume_to_gain(255) - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn los_numeros_de_pista_no_se_repiten() {
        let shared = Shared::default();
        let primero = shared.next_token.fetch_add(1, Ordering::Relaxed);
        let segundo = shared.next_token.fetch_add(1, Ordering::Relaxed);
        assert_ne!(primero, segundo);
    }

    #[test]
    fn quitar_o_cortar_una_pista_ajena_no_toca_la_que_suena() {
        // Sin dispositivo no hay `Player` que registrar: se comprueba que con el registro vacío
        // cortar o limpiar cualquier número es inocuo.
        let shared = Shared::default();
        shared.stop(7);
        shared.clear_active(7);
        assert!(shared.with_active(|_| ()).is_none());
    }

    #[test]
    fn el_reproductor_se_puede_enviar_y_compartir_entre_hilos() {
        fn exige<T: Send + Sync>() {}
        exige::<RodioMusicPlayer>();
        assert!(format!("{:?}", RodioMusicPlayer::new()).contains("RodioMusicPlayer"));
    }
}
