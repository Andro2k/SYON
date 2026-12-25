//! La música del engine: la cola, un único trabajador que abre y reproduce las pistas de una en
//! una y los comandos del chat que la manejan (diseño 011, secciones 6 a 9).
//!
//! El bus nunca espera a la red ni al sonido: el consumidor de comandos lanza cada petición en su
//! propia tarea, y el trabajador de reproducción es quien toca el dispositivo de audio.

use crate::{
    AppPaths, ChatHandle, EventBus,
    builtin::{BuiltinCooldowns, invokes, permits},
    commands::{authorized, filtered, may_give_commands, parse_command, plain},
    tts::until_stopped,
};
use std::sync::{OnceLock, Weak};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fmt,
    ops::Deref,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, Instant, SystemTime},
};
use syon_app::{
    BuiltinCommand, ChatSettings, EnqueueError, HISTORY_LIMIT, MAX_PLAYLIST_TRACKS, MAX_VOLUME,
    MediaCommand, MediaSession, MinimumChatRole, MusicLimits, MusicPlayer, MusicPlayerError,
    MusicQuery, MusicSettings, MusicState, MusicStore, MusicStoreError, NowPlaying,
    OutputSelection, OverlayEvent, OverlayPublisher, PlayOutcome, Playlist, PlaylistNameError,
    PlaylistSummary, QueryError, QueueEntry, RepeatMode, Requester, TopTrack, Track, TrackAudio,
    TrackSource, TrackSourceError, TrackSourceFuture, VideoId, classify_music_query,
};
use syon_domain::{ChatRoles, Event, EventKind, Platform, Timestamp};
use syon_music_rodio::RodioMusicPlayer;
use syon_music_youtube::YoutubeClient;
use syon_storage_sqlite::SqliteMusicStore;
use tokio::{
    runtime::Handle,
    sync::{Notify, watch},
    task::JoinHandle,
};

/// Cuánto tiempo vale una búsqueda guardada antes de volver a pedirla a la red.
const SEARCH_CACHE_TTL: Duration = Duration::from_secs(24 * 60 * 60);
/// Cuánto lleva sonando una pista cuando se empieza a abrir la siguiente.
const PREFETCH_DELAY: Duration = Duration::from_secs(10);
/// Peticiones del chat que pueden estar a la vez esperando a la red.
const MAX_IN_FLIGHT: usize = 8;
/// Posiciones por mensaje en la respuesta de `playlist`, como en MiniKick.
const POSITIONS_PER_MESSAGE: usize = 8;
/// Mensajes como máximo en la respuesta de `playlist`.
const MAX_PLAYLIST_MESSAGES: usize = 3;
/// Caracteres máximos de un título o nombre dentro de una respuesta del chat.
const MAX_REPLY_TEXT_CHARS: usize = 60;

/// Porcentaje del volumen con que suena la música mientras habla la voz.
const DUCK_PERCENT: u8 = 30;
/// Cuánto espera la música, tras callar la voz, antes de recuperar su volumen: entre dos frases
/// seguidas no sube y baja.
const DUCK_RELEASE: Duration = Duration::from_millis(600);

/// Quien avisa al chat de una plataforma de algo que ocurrió sin que nadie lo pidiera ahora, como
/// una pista que no se pudo abrir.
pub(crate) type Announcer = Arc<dyn Fn(Platform, String) + Send + Sync>;

/// Lo que el servicio necesita del mundo exterior, cada pieza detrás de su puerto.
pub(crate) struct MusicPorts {
    pub(crate) source: Arc<dyn TrackSource>,
    pub(crate) player: Arc<dyn MusicPlayer>,
    pub(crate) store: Arc<dyn MusicStore>,
    pub(crate) overlay: Option<Arc<dyn OverlayPublisher>>,
    pub(crate) media: Option<Box<dyn MediaSession>>,
    pub(crate) announce: Option<Announcer>,
}

/// Por qué no se pudo pedir una pista.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MusicError {
    /// El texto no sirve como petición.
    Query(QueryError),
    /// La cola no acepta la pista.
    Enqueue(EnqueueError),
    /// La fuente no la encontró o no pudo darla.
    Source(TrackSourceError),
}

impl fmt::Display for MusicError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Query(error) => error.fmt(f),
            Self::Enqueue(error) => error.fmt(f),
            Self::Source(error) => error.fmt(f),
        }
    }
}

impl Error for MusicError {}

/// Por qué no se pudo gestionar una playlist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaylistError {
    /// El nombre no sirve.
    Name(PlaylistNameError),
    /// No hay una playlist con ese nombre.
    NotFound,
    /// Ya hay una playlist con ese nombre.
    AlreadyExists,
    /// La playlist ya tiene el máximo de pistas.
    Full {
        /// Máximo de pistas de una playlist.
        max: usize,
    },
    /// No hay una pista en esa posición.
    NoSuchPosition,
    /// El texto de la pista no sirve como petición.
    Query(QueryError),
    /// La fuente no encontró la pista o no pudo darla.
    Source(TrackSourceError),
    /// Falló el almacén.
    Store(MusicStoreError),
}

impl fmt::Display for PlaylistError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name(error) => error.fmt(f),
            Self::NotFound => f.write_str("no hay una playlist con ese nombre"),
            Self::AlreadyExists => f.write_str("ya hay una playlist con ese nombre"),
            Self::Full { max } => write!(f, "la playlist ya tiene el máximo de {max} pistas"),
            Self::NoSuchPosition => f.write_str("no hay una pista en esa posición"),
            Self::Query(error) => error.fmt(f),
            Self::Source(error) => error.fmt(f),
            Self::Store(error) => error.fmt(f),
        }
    }
}

impl Error for PlaylistError {}

impl From<MusicStoreError> for PlaylistError {
    fn from(error: MusicStoreError) -> Self {
        Self::Store(error)
    }
}

/// Lo que ocurrió al encolar una playlist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaylistPlay {
    /// Pistas que entraron a la cola.
    pub queued: usize,
    /// Pistas que no entraron: la cola estaba llena o no tenían duración conocida.
    pub skipped: usize,
}

/// Una pista que entró a la cola.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Requested {
    /// La pista.
    pub track: Track,
    /// Su posición entre las que esperan, desde 1.
    pub position: usize,
    /// No suena nada y esta es la primera: empezará enseguida.
    pub starts_now: bool,
}

/// Una pista que suena, para responder «qué suena».
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NowPlayingInfo {
    /// La pista y quien la pidió.
    pub entry: QueueEntry,
    /// Está en pausa.
    pub paused: bool,
    /// Por dónde va, redondeado a segundos para que la interfaz no se redibuje más de una vez por segundo. `None` si
    /// el reproductor aún no empezó a dar audio.
    pub position: Option<Duration>,
}

/// El peso máximo de una pista, en bytes.
/// Traduce lo que se pulsa en los controles del sistema. La referencia es débil para no alargar la vida de la música.
fn media_handler(target: Arc<OnceLock<Weak<Core>>>) -> Box<dyn Fn(MediaCommand) + Send + Sync> {
    Box::new(move |command| {
        let Some(core) = target.get().and_then(Weak::upgrade) else {
            return;
        };
        let music = MusicHandle { core };
        let applied = match command {
            MediaCommand::Play => music.resume(),
            MediaCommand::Pause => music.pause(),
            MediaCommand::Next => music.skip(),
            MediaCommand::Previous => music.previous(),
        };
        if !applied {
            log::debug!("música: el control {command:?} del sistema no tenía a qué aplicarse");
        }
    })
}

fn track_bytes(settings: &MusicSettings) -> u64 {
    settings.max_track_mb.saturating_mul(1024 * 1024)
}

/// Estado que comparten el manejador, el trabajador y el consumidor del chat.
struct Core {
    source: Arc<dyn TrackSource>,
    player: Arc<dyn MusicPlayer>,
    store: Arc<dyn MusicStore>,
    overlay: Option<Arc<dyn OverlayPublisher>>,
    media: Option<Box<dyn MediaSession>>,
    announce: Option<Announcer>,
    max_track_bytes: AtomicU64,
    persist_queue: AtomicBool,
    prefetch_delay: Duration,
    state: Mutex<State>,
    /// La voz está hablando: la música suena más bajo (diseño 011, D4).
    ducked: AtomicBool,
    /// Despierta al trabajador cuando llega una pista a una cola vacía.
    wake: Notify,
    /// Cada salto suma uno: el trabajador corta la pista en curso si cambió desde que la tomó.
    skip: watch::Sender<u64>,
    /// El salto en curso es el de «anterior»: la pista que se deja no entra al historial.
    going_back: AtomicBool,
    prefetched: Mutex<Option<(VideoId, TrackAudio)>>,
    /// Por qué falló la última pista que no sonó; se borra al empezar la siguiente.
    last_failure: Mutex<Option<String>>,
    prefetch_task: Mutex<Option<JoinHandle<()>>>,
}

struct State {
    queue: syon_app::MusicQueue,
    volume: u8,
}

impl Core {
    fn new(settings: &MusicSettings, ports: MusicPorts, prefetch_delay: Duration) -> Arc<Self> {
        let mut queue = syon_app::MusicQueue::new(MusicLimits::from(settings));
        let mut volume = settings.volume.min(MAX_VOLUME);
        if settings.persist_queue {
            match ports.store.load_state() {
                Ok(saved) => {
                    volume = saved.volume.unwrap_or(volume).min(MAX_VOLUME);
                    let restored = queue.restore(saved.queue);
                    if restored > 0 {
                        log::info!("música: se recuperaron {restored} pistas de la cola guardada");
                    }
                }
                Err(error) => log::warn!("música: no se pudo leer la cola guardada: {error}"),
            }
        }
        let (skip, _) = watch::channel(0);
        Arc::new(Self {
            source: ports.source,
            player: ports.player,
            store: ports.store,
            overlay: ports.overlay,
            media: ports.media,
            announce: ports.announce,
            max_track_bytes: AtomicU64::new(track_bytes(settings)),
            persist_queue: AtomicBool::new(settings.persist_queue),
            prefetch_delay,
            state: Mutex::new(State { queue, volume }),
            ducked: AtomicBool::new(false),
            wake: Notify::new(),
            skip,
            going_back: AtomicBool::new(false),
            prefetched: Mutex::new(None),
            last_failure: Mutex::new(None),
            prefetch_task: Mutex::new(None),
        })
    }

    /// El volumen con que suena la música ahora: el elegido, o su parte baja si habla la voz.
    fn effective_volume(&self) -> u8 {
        let volume = self.state().volume;
        if self.ducked.load(Ordering::SeqCst) {
            u8::try_from(u16::from(volume) * u16::from(DUCK_PERCENT) / 100).unwrap_or(volume)
        } else {
            volume
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn now() -> Timestamp {
        Timestamp::from(SystemTime::now())
    }

    /// Guarda el volumen y la cola (con la pista que suena la primera) si está activado.
    fn save(&self) {
        if !self.persist_queue.load(Ordering::Relaxed) {
            return;
        }
        let saved = {
            let state = self.state();
            MusicState {
                volume: Some(state.volume),
                queue: state
                    .queue
                    .current()
                    .into_iter()
                    .chain(state.queue.upcoming())
                    .cloned()
                    .collect(),
            }
        };
        if let Err(error) = self.store.save_state(&saved) {
            log::warn!("música: no se pudo guardar la cola: {error}");
        }
    }

    fn publish(&self, playing: Option<NowPlaying>) {
        if let Some(media) = &self.media {
            media.update(playing.as_ref());
        }
        let Some(overlay) = &self.overlay else {
            return;
        };
        if let Err(error) = overlay.publish(OverlayEvent::Music(playing)) {
            log::debug!("música: no se pudo publicar en el overlay: {error}");
        }
    }

    /// Lo que suena ahora, tal como lo ve el overlay.
    fn now_playing_event(&self) -> Option<NowPlaying> {
        let entry = self.state().queue.current().cloned()?;
        let position = self.player.position().unwrap_or_default();
        Some(NowPlaying {
            title: entry.track.title.clone(),
            artist: entry.track.artist.clone(),
            thumbnail: entry.track.thumbnail.clone(),
            duration_ms: millis(entry.track.duration),
            position_ms: millis(position),
            paused: self.player.is_paused(),
            requester: entry.requester.map(|requester| requester.name),
        })
    }

    /// El audio de la pista: el que ya se abrió por adelantado, si es el de esta, o uno nuevo.
    async fn audio_for(&self, track: &Track) -> Result<TrackAudio, TrackSourceError> {
        let early = self
            .prefetched
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some((id, audio)) = early
            && id == track.id
        {
            return Ok(audio);
        }
        self.source
            .open(track, self.max_track_bytes.load(Ordering::Relaxed))
            .await
    }

    fn stop_prefetch(&self) {
        if let Some(task) = self
            .prefetch_task
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
            task.abort();
        }
    }

    fn announce(&self, platform: Platform, text: String) {
        if let Some(announce) = &self.announce {
            announce(platform, text);
        }
    }
}

/// Abre la pista que sigue cuando la actual lleva un tiempo sonando, para que la pausa entre
/// pistas no sea la de la red. Si falla no se dice nada: lo intentará el trabajador al tocarla.
async fn prefetch_next(core: Arc<Core>) {
    tokio::time::sleep(core.prefetch_delay).await;
    let next = core
        .state()
        .queue
        .peek_next()
        .map(|entry| entry.track.clone());
    let Some(track) = next else {
        return;
    };
    match core
        .source
        .open(&track, core.max_track_bytes.load(Ordering::Relaxed))
        .await
    {
        Ok(audio) => {
            *core
                .prefetched
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some((track.id.clone(), audio));
        }
        Err(error) => log::debug!("música: no se pudo abrir por adelantado: {error}"),
    }
}

/// Fuente que nunca da nada, para cuando no se pudo crear el cliente de YouTube: la música sigue
/// arrancando y cada petición recibe un error claro en lugar de un fallo mudo.
struct NoSource;

impl TrackSource for NoSource {
    fn search<'a>(&'a self, _query: &'a str) -> TrackSourceFuture<'a, Track> {
        Box::pin(async { Err(no_client()) })
    }

    fn lookup<'a>(&'a self, _id: &'a VideoId) -> TrackSourceFuture<'a, Track> {
        Box::pin(async { Err(no_client()) })
    }

    fn open<'a>(&'a self, _track: &'a Track, _max_bytes: u64) -> TrackSourceFuture<'a, TrackAudio> {
        Box::pin(async { Err(no_client()) })
    }
}

fn no_client() -> TrackSourceError {
    TrackSourceError::Unavailable("el cliente de YouTube no está disponible".into())
}

/// Por qué no sonó una pista.
enum PlayFailure {
    Source(TrackSourceError),
    Player(MusicPlayerError),
}

async fn play_entry(core: &Arc<Core>, entry: &QueueEntry) -> Result<(), PlayFailure> {
    let audio = core
        .audio_for(&entry.track)
        .await
        .map_err(PlayFailure::Source)?;
    let volume = core.effective_volume();
    core.publish(core.now_playing_event());
    let task = tokio::spawn(prefetch_next(Arc::clone(core)));
    *core
        .prefetch_task
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = Some(task);
    core.player
        .play(&audio, volume)
        .await
        .map_err(PlayFailure::Player)
}

async fn run_worker(core: Arc<Core>) {
    let mut skip = core.skip.subscribe();
    loop {
        // Se marca lo visto antes de tomar la pista: un salto posterior corta esta y uno anterior
        // ya no importa.
        drop(skip.borrow_and_update());
        core.going_back.store(false, Ordering::SeqCst);
        let entry = {
            let mut state = core.state();
            let entry = state.queue.start_next().cloned();
            // Con el aleatorio, la siguiente ya se deja elegida para que la cola muestre la que sonará.
            state.queue.shuffle_next(random_below);
            entry
        };
        let Some(entry) = entry else {
            core.publish(None);
            core.wake.notified().await;
            continue;
        };
        core.save();
        *core
            .last_failure
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
        let outcome = match until_stopped(play_entry(&core, &entry), skip.changed()).await {
            Some(Ok(())) => PlayOutcome::Finished,
            None => PlayOutcome::Skipped,
            Some(Err(failure)) => {
                report_failure(&core, &entry, &failure);
                PlayOutcome::Failed
            }
        };
        core.stop_prefetch();
        let finished = {
            let mut state = core.state();
            if outcome == PlayOutcome::Skipped && core.going_back.swap(false, Ordering::SeqCst) {
                // «Anterior»: la pista que se deja no entra al historial, para poder seguir retrocediendo.
                state.queue.discard_current();
                None
            } else {
                let finished = state.queue.finish_current(outcome, Core::now()).cloned();
                if outcome == PlayOutcome::Finished {
                    state.queue.repeat_finished(&entry);
                }
                finished
            }
        };
        if let Some(history) = finished
            && let Err(error) = core.store.record_history(&history)
        {
            log::warn!("música: no se pudo guardar el historial: {error}");
        }
        core.save();
    }
}

fn report_failure(core: &Core, entry: &QueueEntry, failure: &PlayFailure) {
    let reason = match failure {
        PlayFailure::Source(error) => error.to_string(),
        PlayFailure::Player(error) => error.to_string(),
    };
    log::warn!("música: se salta una pista: {reason}");
    *core
        .last_failure
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = Some(reason.clone());
    if let Some(requester) = &entry.requester {
        core.announce(
            requester.platform,
            format!(
                "No pude reproducir «{}»: {}.",
                shorten(&entry.track.title),
                shorten(&reason)
            ),
        );
    }
}

/// Un índice al azar menor que `len` (que no es 0).
fn random_below(len: usize) -> usize {
    let mut bytes = [0_u8; 8];
    rand::fill(&mut bytes);
    let len = u64::try_from(len).unwrap_or(u64::MAX).max(1);
    usize::try_from(u64::from_le_bytes(bytes) % len).unwrap_or(0)
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

/// Texto de una sola línea y acotado, para ponerlo en una respuesta del chat.
fn shorten(text: &str) -> String {
    plain(text).chars().take(MAX_REPLY_TEXT_CHARS).collect()
}

/// El manejador de la música para quien no corre en el runtime asíncrono, como la interfaz: lo mismo que
/// [`MusicHandle`] (se usa con `Deref`) más las dos operaciones que consultan YouTube, que aquí esperan la respuesta.
/// Esas dos bloquean el hilo que las llama: se usan desde un hilo propio, nunca desde una tarea asíncrona ni desde
/// el hilo de dibujo.
#[derive(Clone)]
pub struct BlockingMusic {
    music: MusicHandle,
    runtime: Handle,
}

impl BlockingMusic {
    pub(crate) fn new(music: MusicHandle, runtime: Handle) -> Self {
        Self { music, runtime }
    }

    /// Como [`MusicHandle::request`], esperando a que la fuente responda.
    pub fn request_blocking(
        &self,
        text: &str,
        requester: Option<Requester>,
    ) -> Result<Requested, MusicError> {
        self.runtime.block_on(self.music.request(text, requester))
    }

    /// Como [`MusicHandle::add_to_playlist`], esperando a que la fuente responda.
    pub fn add_to_playlist_blocking(&self, name: &str, text: &str) -> Result<Track, PlaylistError> {
        self.runtime
            .block_on(self.music.add_to_playlist(name, text))
    }
}

impl Deref for BlockingMusic {
    type Target = MusicHandle;

    fn deref(&self) -> &MusicHandle {
        &self.music
    }
}

/// Manejador de la música. Es barato de clonar: las copias comparten la cola y el trabajador.
#[derive(Clone)]
pub struct MusicHandle {
    core: Arc<Core>,
}

impl MusicHandle {
    /// Pide una pista por búsqueda o por enlace. Con `requester` pasa por los límites de la cola;
    /// sin él es una pista del streamer y solo exige sitio y duración conocida.
    pub async fn request(
        &self,
        text: &str,
        requester: Option<Requester>,
    ) -> Result<Requested, MusicError> {
        let query = classify_music_query(text).map_err(MusicError::Query)?;
        if let Some(requester) = &requester {
            self.core
                .state()
                .queue
                .check_request(requester, Core::now())
                .map_err(MusicError::Enqueue)?;
        }
        let track = self.resolve(&query).await.map_err(MusicError::Source)?;
        self.enqueue(track, requester)
    }

    /// Encola una pista que ya se conoce, sin consultar la fuente.
    pub fn enqueue(
        &self,
        track: Track,
        requester: Option<Requester>,
    ) -> Result<Requested, MusicError> {
        let (position, starts_now) = {
            let mut state = self.core.state();
            let position = state
                .queue
                .enqueue(track.clone(), requester, Core::now())
                .map_err(MusicError::Enqueue)?;
            (position, state.queue.current().is_none() && position == 1)
        };
        self.core.save();
        self.core.wake.notify_one();
        Ok(Requested {
            track,
            position,
            starts_now,
        })
    }

    async fn resolve(&self, query: &MusicQuery) -> Result<Track, TrackSourceError> {
        match query {
            MusicQuery::Video(id) => self.core.source.lookup(id).await,
            MusicQuery::Search(text) => {
                let newer_than = Timestamp::from_unix_ms(
                    Core::now()
                        .as_unix_ms()
                        .saturating_sub(i64::try_from(SEARCH_CACHE_TTL.as_millis()).unwrap_or(0)),
                );
                if let Ok(Some(track)) = self.core.store.cached_search(text, newer_than) {
                    return Ok(track);
                }
                let track = self.core.source.search(text).await?;
                if let Err(error) = self.core.store.cache_search(text, &track, Core::now()) {
                    log::debug!("música: no se pudo guardar la búsqueda: {error}");
                }
                Ok(track)
            }
        }
    }

    /// Las playlists guardadas, con su número de pistas.
    pub fn playlists(&self) -> Result<Vec<PlaylistSummary>, PlaylistError> {
        Ok(self.core.store.list_playlists()?)
    }

    /// Las pistas de una playlist, por orden.
    pub fn playlist_tracks(&self, name: &str) -> Result<Vec<Track>, PlaylistError> {
        Ok(self.load_playlist(name)?.tracks)
    }

    /// Crea una playlist vacía. Falla si ya hay una con ese nombre, sin distinguir mayúsculas.
    pub fn create_playlist(&self, name: &str) -> Result<(), PlaylistError> {
        let playlist = Playlist::new(name).map_err(PlaylistError::Name)?;
        if self.core.store.load_playlist(playlist.name())?.is_some() {
            return Err(PlaylistError::AlreadyExists);
        }
        Ok(self.core.store.save_playlist(&playlist)?)
    }

    /// Busca o abre una pista, como al pedirla, y la añade al final de la playlist.
    pub async fn add_to_playlist(&self, name: &str, text: &str) -> Result<Track, PlaylistError> {
        let mut playlist = self.load_playlist(name)?;
        if playlist.tracks.len() >= MAX_PLAYLIST_TRACKS {
            return Err(PlaylistError::Full {
                max: MAX_PLAYLIST_TRACKS,
            });
        }
        let query = classify_music_query(text).map_err(PlaylistError::Query)?;
        let track = self.resolve(&query).await.map_err(PlaylistError::Source)?;
        playlist.tracks.push(track.clone());
        self.core.store.save_playlist(&playlist)?;
        Ok(track)
    }

    /// Borra la playlist `name` con todas sus pistas. No toca la cola.
    pub fn delete_playlist(&self, name: &str) -> Result<(), PlaylistError> {
        let name = Playlist::new(name).map_err(PlaylistError::Name)?;
        if self.core.store.delete_playlist(name.name())? {
            Ok(())
        } else {
            Err(PlaylistError::NotFound)
        }
    }

    /// Quita la pista en esa posición (desde 1) de la playlist y la devuelve.
    pub fn remove_from_playlist(
        &self,
        name: &str,
        position: usize,
    ) -> Result<Track, PlaylistError> {
        let mut playlist = self.load_playlist(name)?;
        if position == 0 || position > playlist.tracks.len() {
            return Err(PlaylistError::NoSuchPosition);
        }
        let track = playlist.tracks.remove(position - 1);
        self.core.store.save_playlist(&playlist)?;
        Ok(track)
    }

    /// Encola la playlist como pistas del streamer: por delante de lo que espera si `front`, o al
    /// final. Solo cuenta el tamaño de la cola, no el límite por persona ni la duración máxima.
    pub fn play_playlist(&self, name: &str, front: bool) -> Result<PlaylistPlay, PlaylistError> {
        let tracks = self.load_playlist(name)?.tracks;
        let total = tracks.len();
        let playable: Vec<Track> = tracks
            .into_iter()
            .filter(|track| !track.duration.is_zero())
            .collect();
        let queued = {
            let mut state = self.core.state();
            if front {
                state.queue.enqueue_front(playable)
            } else {
                let mut queued = 0;
                for track in playable {
                    if state.queue.enqueue(track, None, Core::now()).is_err() {
                        break;
                    }
                    queued += 1;
                }
                queued
            }
        };
        if queued > 0 {
            self.core.save();
            self.core.wake.notify_one();
        }
        Ok(PlaylistPlay {
            queued,
            skipped: total - queued,
        })
    }

    fn load_playlist(&self, name: &str) -> Result<Playlist, PlaylistError> {
        self.core
            .store
            .load_playlist(name)?
            .ok_or(PlaylistError::NotFound)
    }

    /// Salta la pista que suena. Devuelve `false` si no suena ninguna.
    pub fn skip(&self) -> bool {
        let playing = self.core.state().queue.current().is_some();
        if playing {
            self.core.skip.send_modify(|count| *count += 1);
        }
        playing
    }

    /// Vuelve a la pista anterior: la última que sonó (sin las que fallaron) pasa al frente de la cola y, si suena otra,
    /// se corta para que empiece. Si esta ejecución aún no tiene historial se usa el guardado, y si no suena nada, la
    /// última que sonó vuelve a sonar. Devuelve `false` si no hay ninguna a la que volver o la cola está llena.
    pub fn previous(&self) -> bool {
        let (mut went_back, playing) = {
            let mut state = self.core.state();
            let went_back = state.queue.go_back();
            (went_back, state.queue.current().is_some())
        };
        if !went_back && let Some(track) = self.recent_tracks(1).into_iter().next() {
            went_back = self.core.state().queue.enqueue_front([track]) > 0;
        }
        if !went_back {
            return false;
        }
        self.core.save();
        if playing {
            self.core.going_back.store(true, Ordering::SeqCst);
            self.core.skip.send_modify(|count| *count += 1);
        } else {
            self.core.wake.notify_one();
        }
        true
    }

    /// Si la siguiente pista se elige al azar entre las que esperan.
    pub fn shuffle(&self) -> bool {
        self.core.state().queue.shuffle()
    }

    /// Activa o apaga el modo aleatorio; al activarlo, la siguiente pista ya queda elegida.
    pub fn set_shuffle(&self, shuffle: bool) {
        {
            let mut state = self.core.state();
            state.queue.set_shuffle(shuffle);
            state.queue.shuffle_next(random_below);
        }
        self.core.save();
    }

    /// Qué pasa cuando una pista termina de sonar.
    pub fn repeat(&self) -> RepeatMode {
        self.core.state().queue.repeat()
    }

    /// Cambia el modo de repetición.
    pub fn set_repeat(&self, repeat: RepeatMode) {
        self.core.state().queue.set_repeat(repeat);
    }

    /// Pausa la pista que suena. Devuelve `false` si no suena ninguna.
    pub fn pause(&self) -> bool {
        if self.core.state().queue.current().is_none() {
            return false;
        }
        self.core.player.pause();
        self.core.publish(self.core.now_playing_event());
        true
    }

    /// Reanuda la pista en pausa. Devuelve `false` si no suena ninguna.
    pub fn resume(&self) -> bool {
        if self.core.state().queue.current().is_none() {
            return false;
        }
        self.core.player.resume();
        self.core.publish(self.core.now_playing_event());
        true
    }

    /// El volumen actual, de 0 a 100.
    pub fn volume(&self) -> u8 {
        self.core.state().volume
    }

    /// Baja o recupera el volumen de la música porque habla la voz. El volumen elegido no cambia.
    fn set_ducked(&self, ducked: bool) {
        if self.core.ducked.swap(ducked, Ordering::SeqCst) != ducked {
            self.core.player.set_volume(self.core.effective_volume());
        }
    }

    /// Cambia el volumen (un valor mayor de 100 se lleva a 100) y lo guarda.
    pub fn set_volume(&self, volume: u8) -> u8 {
        let volume = volume.min(MAX_VOLUME);
        self.core.state().volume = volume;
        self.core.player.set_volume(self.core.effective_volume());
        self.core.save();
        volume
    }

    /// La pista que suena y si está en pausa.
    pub fn now_playing(&self) -> Option<NowPlayingInfo> {
        let entry = self.core.state().queue.current().cloned()?;
        Some(NowPlayingInfo {
            entry,
            paused: self.core.player.is_paused(),
            position: self
                .core
                .player
                .position()
                .map(|position| Duration::from_secs(position.as_secs())),
        })
    }

    /// Las últimas pistas que sonaron, sin repetir, la más reciente primero y sin las que fallaron. Si el historial no
    /// se puede leer, queda vacío y se avisa en el registro.
    pub fn recent_tracks(&self, limit: usize) -> Vec<Track> {
        let history = match self.core.store.recent_history(HISTORY_LIMIT) {
            Ok(history) => history,
            Err(error) => {
                log::warn!("música: no se pudo leer el historial: {error}");
                return Vec::new();
            }
        };
        let mut seen = HashSet::new();
        history
            .into_iter()
            .filter(|item| item.outcome != PlayOutcome::Failed)
            .map(|item| item.entry.track)
            .filter(|track| seen.insert(track.id.clone()))
            .take(limit)
            .collect()
    }

    /// Las pistas que más veces sonaron según el historial, con cuántas veces. Si no se puede leer, queda vacío y se
    /// avisa en el registro.
    pub fn top_tracks(&self, limit: usize) -> Vec<TopTrack> {
        self.core.store.top_tracks(limit).unwrap_or_else(|error| {
            log::warn!("música: no se pudo leer el ranking: {error}");
            Vec::new()
        })
    }

    /// Las pistas que esperan y pidió esa persona, con su posición desde 1.
    pub fn positions_of(&self, requester: &Requester) -> Vec<(usize, Track)> {
        let state = self.core.state();
        state
            .queue
            .positions_of(requester)
            .into_iter()
            .filter_map(|position| {
                let entry = state.queue.entry_at(position)?;
                Some((position, entry.track.clone()))
            })
            .collect()
    }

    /// Quita de la cola la pista que espera en `position` (desde 1), si sigue siendo `id`.
    pub fn remove_queued(&self, position: usize, id: &VideoId) -> Option<QueueEntry> {
        let removed = self.core.state().queue.remove_at(position, id);
        if removed.is_some() {
            self.core.save();
        }
        removed
    }

    /// Cambia de sitio una pista que espera; las posiciones van desde 1. Devuelve si se movió.
    pub fn move_queued(&self, from: usize, id: &VideoId, to: usize) -> bool {
        let moved = self.core.state().queue.move_entry(from, id, to);
        if moved {
            self.core.save();
        }
        moved
    }

    /// Añade al final de la playlist una pista que ya se conoce, sin consultar la fuente.
    pub fn add_track_to_playlist(&self, name: &str, track: Track) -> Result<(), PlaylistError> {
        let mut playlist = self.load_playlist(name)?;
        if playlist.tracks.len() >= MAX_PLAYLIST_TRACKS {
            return Err(PlaylistError::Full {
                max: MAX_PLAYLIST_TRACKS,
            });
        }
        playlist.tracks.push(track);
        Ok(self.core.store.save_playlist(&playlist)?)
    }

    /// La pista que espera en esa posición, desde 1.
    pub fn entry_at(&self, position: usize) -> Option<QueueEntry> {
        self.core.state().queue.entry_at(position).cloned()
    }

    /// Cómo terminó la última pista que dejó de sonar, si alguna.
    pub fn last_outcome(&self) -> Option<PlayOutcome> {
        self.core
            .state()
            .queue
            .history()
            .next()
            .map(|entry| entry.outcome)
    }

    /// Por qué no sonó la última pista que falló, sin datos internos, o `None` si la última sonó.
    pub fn last_failure(&self) -> Option<String> {
        self.core
            .last_failure
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Cuántas pistas esperan, sin contar la que suena.
    pub fn upcoming_len(&self) -> usize {
        self.core.state().queue.upcoming_len()
    }
}

/// La música en marcha: el manejador y las tareas que la sirven. Al soltarla, corta lo que suene.
pub(crate) struct MusicService {
    handle: MusicHandle,
    tasks: Vec<JoinHandle<()>>,
    /// La tarea que baja el volumen mientras habla la voz, si está enlazada.
    duck_task: Option<JoinHandle<()>>,
}

impl MusicService {
    /// Lanza la música con los adaptadores reales: el cliente de YouTube, el reproductor de
    /// `rodio` y la base de datos `syon.sqlite3`. Con `chat` avisa de las pistas que no pudo
    /// abrir y responde a los comandos de los espectadores.
    pub(crate) fn with_adapters(
        runtime: &Handle,
        settings: &MusicSettings,
        paths: &AppPaths,
        overlay: Option<Arc<dyn OverlayPublisher>>,
        chat: &ChatHandle,
        output: &OutputSelection,
    ) -> Self {
        let source: Arc<dyn TrackSource> = match YoutubeClient::new() {
            Ok(client) => Arc::new(client),
            Err(error) => {
                log::error!("música: no se pudo crear el cliente de YouTube: {error}");
                Arc::new(NoSource)
            }
        };
        let announcer = {
            let (chat, runtime) = (chat.clone(), runtime.clone());
            Arc::new(move |platform: Platform, text: String| {
                let chat = chat.clone();
                runtime.spawn(async move {
                    chat.send_async(&[platform], &text).await;
                });
            }) as Announcer
        };
        // Los controles del sistema nacen antes que la música: la referencia se rellena al arrancarla.
        let target: Arc<OnceLock<Weak<Core>>> = Arc::default();
        let media = syon_media_windows::media_session(media_handler(Arc::clone(&target)));
        let service = Self::start(
            runtime,
            settings,
            MusicPorts {
                source,
                player: Arc::new(RodioMusicPlayer::with_output(output.clone())),
                media,
                store: Arc::new(SqliteMusicStore::new(paths.database_file())),
                overlay,
                announce: Some(announcer),
            },
        );
        // Solo se rellena aquí, una vez: el valor no puede estar ya puesto.
        let _ = target.set(Arc::downgrade(&service.handle.core));
        service
    }

    /// Aplica los límites de `[music]` sin cortar lo que suena. El volumen y los comandos no se tocan.
    pub(crate) fn apply_limits(&self, settings: &MusicSettings) {
        let core = &self.handle.core;
        core.state().queue.set_limits(MusicLimits::from(settings));
        core.max_track_bytes
            .store(track_bytes(settings), Ordering::Relaxed);
        core.persist_queue
            .store(settings.persist_queue, Ordering::Relaxed);
        core.save();
    }

    /// Lanza el trabajador en `runtime`.
    pub(crate) fn start(runtime: &Handle, settings: &MusicSettings, ports: MusicPorts) -> Self {
        Self::start_with(runtime, settings, ports, PREFETCH_DELAY)
    }

    fn start_with(
        runtime: &Handle,
        settings: &MusicSettings,
        ports: MusicPorts,
        prefetch_delay: Duration,
    ) -> Self {
        let core = Core::new(settings, ports, prefetch_delay);
        core.player.set_volume(core.effective_volume());
        let worker = runtime.spawn(run_worker(Arc::clone(&core)));
        // Lo que se recuperó de la cola guardada empieza a sonar sin que nadie lo pida.
        core.wake.notify_one();
        Self {
            handle: MusicHandle { core },
            tasks: vec![worker],
            duck_task: None,
        }
    }

    /// Enlaza la música con la voz: mientras `speaking` valga `true` suena al 30 % de su volumen y,
    /// al callar la voz, recupera el suyo tras una breve espera. Enlazar de nuevo sustituye al
    /// anterior. Se engancha al hecho de que suene la voz y no a un motor concreto (diseño 011, D4).
    pub(crate) fn duck_with(
        &mut self,
        runtime: &Handle,
        speaking: watch::Receiver<bool>,
        release: Duration,
    ) {
        if let Some(old) = self.duck_task.take() {
            old.abort();
        }
        let handle = self.handle.clone();
        self.duck_task = Some(runtime.spawn(async move {
            let mut speaking = speaking;
            while speaking.changed().await.is_ok() {
                if *speaking.borrow_and_update() {
                    handle.set_ducked(true);
                } else {
                    tokio::time::sleep(release).await;
                    if !*speaking.borrow() {
                        handle.set_ducked(false);
                    }
                }
            }
        }));
    }

    /// Lo mismo con la espera de liberación de siempre.
    pub(crate) fn duck_with_voice(&mut self, runtime: &Handle, speaking: watch::Receiver<bool>) {
        self.duck_with(runtime, speaking, DUCK_RELEASE);
    }

    pub(crate) fn handle(&self) -> MusicHandle {
        self.handle.clone()
    }

    /// Suscribe al bus un consumidor de los comandos de música del chat (diseño 011, sección 6).
    /// Aplica las mismas reglas que la automatización del chat; cada petición va en su propia
    /// tarea, con un máximo a la vez, para que la red no frene la lectura del bus.
    pub(crate) fn read_chat(
        &mut self,
        runtime: &Handle,
        bus: &EventBus,
        music: &MusicSettings,
        chat: watch::Receiver<ChatSettings>,
        sender: ChatHandle,
    ) {
        let mut receiver = bus.subscribe("music_chat", 256);
        let handle = self.handle.clone();
        let music = music.clone();
        let in_flight = Arc::new(AtomicUsize::new(0));
        let spawner = runtime.clone();
        self.tasks.push(runtime.spawn(async move {
            let mut seen = Recent::default();
            let mut cooldowns = BuiltinCooldowns::default();
            while let Some(event) = receiver.recv().await {
                // Los ajustes del chat se leen en cada mensaje: editar un comando no pide reiniciar.
                let chat = chat.borrow().clone();
                let Some(request) = music_action(&music, &chat, &event) else {
                    continue;
                };
                if seen.duplicate(&request, &event, chat.duplicate_window_seconds) {
                    continue;
                }
                if !cooldowns.admit(
                    &chat,
                    request.command.builtin(),
                    request.platform,
                    request.requester.author_id.as_deref().unwrap_or_default(),
                    Instant::now(),
                ) {
                    continue;
                }
                if in_flight.fetch_add(1, Ordering::SeqCst) >= MAX_IN_FLIGHT {
                    in_flight.fetch_sub(1, Ordering::SeqCst);
                    log::debug!("música: demasiadas peticiones a la vez; se descarta una");
                    continue;
                }
                let (handle, sender, in_flight) =
                    (handle.clone(), sender.clone(), Arc::clone(&in_flight));
                let (music, prefix) = (music.clone(), chat.prefix.clone());
                spawner.spawn(async move {
                    for text in respond(&handle, &music, &prefix, &request).await {
                        sender.send_async(&[request.platform], &text).await;
                    }
                    in_flight.fetch_sub(1, Ordering::SeqCst);
                });
            }
        }));
    }
}

impl Drop for MusicService {
    fn drop(&mut self) {
        self.handle.core.stop_prefetch();
        for task in self.tasks.iter().chain(&self.duck_task) {
            task.abort();
        }
    }
}

/// Un comando de música que alguien escribió en el chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ChatMusic {
    platform: Platform,
    requester: Requester,
    roles: ChatRoles,
    command: MusicCommand,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MusicCommand {
    Request(String),
    Skip,
    Song,
    Pause,
    Resume,
    Playlist(String),
    Volume(String),
}

impl MusicCommand {
    fn builtin(&self) -> BuiltinCommand {
        match self {
            Self::Request(_) => BuiltinCommand::Request,
            Self::Skip => BuiltinCommand::Skip,
            Self::Song => BuiltinCommand::Song,
            Self::Pause => BuiltinCommand::Pause,
            Self::Resume => BuiltinCommand::Resume,
            Self::Playlist(_) => BuiltinCommand::Playlist,
            Self::Volume(_) => BuiltinCommand::Volume,
        }
    }
}

/// El comando de música que contiene un evento del bus, o `None` si no es uno o no debe atenderse.
///
/// Un mensaje se atiende solo si es de otra persona con identidad conocida (como en la
/// automatización del chat, un mensaje propio o de procedencia desconocida nunca se atiende), no
/// lo detienen los filtros de `[chat]` (usuarios ignorados, frases requeridas y bloqueadas) y
/// empieza por el prefijo seguido del nombre de uno de los comandos de `[music.commands]`.
pub(crate) fn music_action(
    music: &MusicSettings,
    chat: &ChatSettings,
    event: &Event,
) -> Option<ChatMusic> {
    let EventKind::Chat(message) = &event.kind else {
        return None;
    };
    if !music.enabled || !may_give_commands(message, &chat.prefix) || message.author_id.is_none() {
        return None;
    }
    if filtered(chat, message) {
        return None;
    }
    let (name, args) = parse_command(&chat.prefix, &message.text)?;
    let names = &music.commands;
    let matches = |builtin, candidate: &str| invokes(chat, builtin, candidate, name);
    let args = args.to_owned();
    let command = if matches(BuiltinCommand::Request, &names.request) {
        MusicCommand::Request(args)
    } else if matches(BuiltinCommand::Skip, &names.skip) {
        MusicCommand::Skip
    } else if matches(BuiltinCommand::Song, &names.song) {
        MusicCommand::Song
    } else if matches(BuiltinCommand::Pause, &names.pause) {
        MusicCommand::Pause
    } else if matches(BuiltinCommand::Resume, &names.resume) {
        MusicCommand::Resume
    } else if matches(BuiltinCommand::Playlist, &names.playlist) {
        MusicCommand::Playlist(args)
    } else if matches(BuiltinCommand::Volume, &names.volume)
        || matches(BuiltinCommand::Volume, "volumen")
    {
        MusicCommand::Volume(args)
    } else {
        return None;
    };
    // Con regla propia decide ella; sin regla, `respond` aplica los permisos de fábrica.
    let mut roles = message.roles;
    if message.is_self == Some(true) {
        roles.broadcaster = true;
    }
    let builtin = command.builtin();
    if chat.builtins.contains_key(&builtin) {
        if !permits(
            chat,
            builtin,
            event.platform,
            message,
            MinimumChatRole::Everyone,
        ) {
            return None;
        }
        if matches!(
            command,
            MusicCommand::Skip
                | MusicCommand::Pause
                | MusicCommand::Resume
                | MusicCommand::Volume(_)
        ) {
            roles.moderator = true;
        }
    }
    Some(ChatMusic {
        platform: event.platform,
        requester: Requester {
            platform: event.platform,
            author_id: message.author_id.clone(),
            name: plain(&message.author.name),
        },
        roles,
        command,
    })
}

/// Mensajes recientes, para no atender dos veces el mismo comando de la misma persona dentro de
/// `duplicate_window_seconds`.
#[derive(Default)]
struct Recent {
    seen: HashMap<(Platform, String, String), Instant>,
}

impl Recent {
    fn duplicate(&mut self, request: &ChatMusic, event: &Event, window_seconds: u64) -> bool {
        let EventKind::Chat(message) = &event.kind else {
            return false;
        };
        let window = Duration::from_secs(window_seconds);
        let now = Instant::now();
        self.seen
            .retain(|_, at| now.saturating_duration_since(*at) < window);
        if window.is_zero() {
            return false;
        }
        let key = (
            request.platform,
            request.requester.author_id.clone().unwrap_or_default(),
            message.text.trim().to_lowercase(),
        );
        self.seen.insert(key, now).is_some()
    }
}

/// Ejecuta un comando y devuelve los mensajes con que se responde, en orden. Puede no haber
/// ninguno: un comando de moderador de alguien que no lo es no recibe respuesta, como en el resto
/// de los comandos del chat.
async fn respond(
    handle: &MusicHandle,
    music: &MusicSettings,
    prefix: &str,
    request: &ChatMusic,
) -> Vec<String> {
    let moderator = authorized(MinimumChatRole::Moderator, request.roles);
    let who = shorten(&request.requester.name);
    match &request.command {
        MusicCommand::Request(text) => {
            vec![reply_request(
                handle.request(text, Some(request.requester.clone())).await,
                &who,
                music,
                prefix,
            )]
        }
        MusicCommand::Skip if moderator => vec![if handle.skip() {
            "Pista saltada.".to_owned()
        } else {
            "No suena nada.".to_owned()
        }],
        MusicCommand::Pause if moderator => vec![if handle.pause() {
            "Música en pausa.".to_owned()
        } else {
            "No suena nada.".to_owned()
        }],
        MusicCommand::Resume if moderator => vec![if handle.resume() {
            "Música reanudada.".to_owned()
        } else {
            "No suena nada.".to_owned()
        }],
        MusicCommand::Song => vec![reply_song(handle.now_playing())],
        MusicCommand::Playlist(args) => reply_playlist(handle, &request.requester, args),
        MusicCommand::Volume(args) => {
            let args = args.trim();
            if args.is_empty() {
                vec![format!("Volumen: {}%.", handle.volume())]
            } else if !moderator {
                Vec::new()
            } else {
                match args.trim_end_matches('%').trim().parse::<u8>() {
                    Ok(volume) if volume <= MAX_VOLUME => {
                        vec![format!("Volumen: {}%.", handle.set_volume(volume))]
                    }
                    _ => vec![format!(
                        "Uso: {prefix}{} [0-{MAX_VOLUME}]",
                        music.commands.volume
                    )],
                }
            }
        }
        MusicCommand::Skip | MusicCommand::Pause | MusicCommand::Resume => Vec::new(),
    }
}

fn reply_request(
    result: Result<Requested, MusicError>,
    who: &str,
    music: &MusicSettings,
    prefix: &str,
) -> String {
    match result {
        Ok(requested) => {
            let title = shorten(&requested.track.title);
            if requested.starts_now {
                format!("{who}, suena «{title}».")
            } else {
                format!(
                    "{who}, «{title}» entra a la cola en la posición {}.",
                    requested.position
                )
            }
        }
        Err(MusicError::Query(QueryError::Empty)) => format!(
            "Uso: {prefix}{} <canción o enlace de YouTube>",
            music.commands.request
        ),
        Err(MusicError::Query(error)) => format!("{who}, {error}."),
        Err(MusicError::Enqueue(error)) => format!("{who}, {error}."),
        Err(MusicError::Source(TrackSourceError::NotFound)) => {
            format!("{who}, no encontré esa pista.")
        }
        Err(MusicError::Source(TrackSourceError::Unavailable(reason))) => {
            format!("{who}, esa pista no está disponible: {}.", shorten(&reason))
        }
        Err(MusicError::Source(_)) => {
            format!("{who}, no pude buscar la pista ahora; prueba en un rato.")
        }
    }
}

fn reply_song(playing: Option<NowPlayingInfo>) -> String {
    let Some(playing) = playing else {
        return "No suena nada.".to_owned();
    };
    let track = &playing.entry.track;
    let mut text = format!("Suena «{}»", shorten(&track.title));
    if !track.artist.is_empty() {
        text.push_str(&format!(" de {}", shorten(&track.artist)));
    }
    if let Some(requester) = &playing.entry.requester {
        text.push_str(&format!(", pedida por {}", shorten(&requester.name)));
    }
    if playing.paused {
        text.push_str(" (en pausa)");
    }
    text.push('.');
    text
}

fn reply_playlist(handle: &MusicHandle, requester: &Requester, args: &str) -> Vec<String> {
    let args = args.trim();
    if !args.is_empty() {
        return vec![
            match args.parse::<usize>().ok().and_then(|n| handle.entry_at(n)) {
                Some(entry) => {
                    let mut text = format!("Posición {args}: «{}»", shorten(&entry.track.title));
                    if let Some(requester) = &entry.requester {
                        text.push_str(&format!(", pedida por {}", shorten(&requester.name)));
                    }
                    text.push('.');
                    text
                }
                None => format!("No hay nada en la posición {}.", shorten(args)),
            },
        ];
    }
    let mine = handle.positions_of(requester);
    if mine.is_empty() {
        return vec!["No tienes pistas en la cola.".to_owned()];
    }
    let total = mine.len();
    let shown = (POSITIONS_PER_MESSAGE * MAX_PLAYLIST_MESSAGES).min(total);
    let mut messages: Vec<String> = mine[..shown]
        .chunks(POSITIONS_PER_MESSAGE)
        .map(|chunk| {
            let items: Vec<String> = chunk
                .iter()
                .map(|(position, track)| format!("{position}: «{}»", shorten(&track.title)))
                .collect();
            format!("Tus pistas en la cola: {}.", items.join(" · "))
        })
        .collect();
    if total > shown {
        messages.push(format!("Y {} más.", total - shown));
    }
    messages
}

#[cfg(test)]
mod tests;
