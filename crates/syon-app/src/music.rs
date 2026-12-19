use std::{
    collections::{HashMap, VecDeque},
    error::Error,
    fmt,
    time::Duration,
};

use syon_domain::{Platform, Timestamp};

use crate::settings::MusicSettings;

/// Longitud de un identificador de vídeo de YouTube.
pub const VIDEO_ID_LEN: usize = 11;

/// Máximo de caracteres de una búsqueda. Una búsqueda más larga se rechaza, no se recorta.
pub const MAX_QUERY_CHARS: usize = 100;

/// Entradas del historial que la cola conserva en memoria; las más antiguas se descartan.
pub const HISTORY_LIMIT: usize = 100;

/// Hosts de YouTube que se aceptan en un enlace. Cualquier otro se rechaza, también uno que solo
/// contenga estos nombres (`youtube.com.otro.com`) o los lleve como usuario (`youtube.com@otro.com`).
const YOUTUBE_HOSTS: &[&str] = &[
    "youtube.com",
    "www.youtube.com",
    "m.youtube.com",
    "music.youtube.com",
    "youtube-nocookie.com",
    "www.youtube-nocookie.com",
    "youtu.be",
];

/// Prefijos de ruta de YouTube que llevan el identificador del vídeo como primer segmento.
const VIDEO_PATH_PREFIXES: &[&str] = &["/shorts/", "/embed/", "/live/"];

/// Identificador de un vídeo de YouTube: exactamente [`VIDEO_ID_LEN`] caracteres entre letras
/// ASCII, dígitos, `-` y `_`. Es lo único que el cliente de YouTube recibe de un enlace de un
/// espectador.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VideoId(String);

impl VideoId {
    /// Valida el texto como identificador de vídeo; `None` si no lo es.
    pub fn parse(text: &str) -> Option<Self> {
        let valid = text.len() == VIDEO_ID_LEN
            && text
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
        valid.then(|| Self(text.to_owned()))
    }

    /// El identificador como texto.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for VideoId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Lo que un espectador pidió con el comando de música, ya validado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MusicQuery {
    /// Una búsqueda de texto, en una sola línea y de [`MAX_QUERY_CHARS`] caracteres como máximo.
    Search(String),
    /// Un vídeo concreto de YouTube.
    Video(VideoId),
}

/// Motivo por el que un texto no sirve como petición de música.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryError {
    /// No quedó nada tras recortar los espacios.
    Empty,
    /// La búsqueda supera [`MAX_QUERY_CHARS`] caracteres.
    TooLong {
        /// Máximo de caracteres admitido.
        max: usize,
    },
    /// El texto lleva caracteres de control que no son espacios.
    InvalidCharacters,
    /// Es un enlace que no es de YouTube, o que usa otro protocolo, un puerto o un usuario.
    ForeignLink,
    /// Es un enlace de YouTube que no apunta a un vídeo, como una lista de reproducción.
    NoVideo,
}

impl fmt::Display for QueryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("la petición está vacía"),
            Self::TooLong { max } => write!(f, "la búsqueda supera los {max} caracteres"),
            Self::InvalidCharacters => f.write_str("la petición lleva caracteres no válidos"),
            Self::ForeignLink => f.write_str("solo se aceptan enlaces de YouTube"),
            Self::NoVideo => f.write_str("el enlace no apunta a un vídeo de YouTube"),
        }
    }
}

impl Error for QueryError {}

/// Clasifica el texto de un espectador como búsqueda o como vídeo de YouTube.
///
/// Un enlace solo se acepta si su host está en la lista de YouTube y apunta a un vídeo
/// (`watch?v=`, `youtu.be/`, `shorts/`, `embed/` o `live/`): del enlace solo sobrevive el
/// identificador, y lo demás se descarta. Si el texto tiene varias palabras y la primera es un
/// enlace, se usa esa y el resto se ignora. Cualquier otra cosa es una búsqueda, con los espacios
/// reducidos a uno.
pub fn classify_music_query(text: &str) -> Result<MusicQuery, QueryError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(QueryError::Empty);
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() && !c.is_whitespace())
    {
        return Err(QueryError::InvalidCharacters);
    }
    let first = trimmed.split_whitespace().next().unwrap_or(trimmed);
    if looks_like_link(first) {
        return parse_link(first).map(MusicQuery::Video);
    }
    let search = trimmed.split_whitespace().collect::<Vec<_>>().join(" ");
    if search.chars().count() > MAX_QUERY_CHARS {
        return Err(QueryError::TooLong {
            max: MAX_QUERY_CHARS,
        });
    }
    Ok(MusicQuery::Search(search))
}

/// Una pista de YouTube con los datos que se muestran y se guardan: sin audio y sin quién la
/// pidió. La pista que suena es una [`QueueEntry`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    /// Vídeo de YouTube del que sale el audio.
    pub id: VideoId,
    /// Título.
    pub title: String,
    /// Artista o canal.
    pub artist: String,
    /// Duración. Una pista sin duración, como un directo, no llega a existir.
    pub duration: Duration,
    /// Dirección de la miniatura, si la hay.
    pub thumbnail: Option<String>,
}

/// Quien pidió una pista desde el chat. Dos peticiones son de la misma persona si coinciden la
/// plataforma y el identificador del autor o, sin él, el nombre sin distinguir mayúsculas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Requester {
    /// Plataforma del chat.
    pub platform: Platform,
    /// Identificador estable del autor en la plataforma, si el evento lo incluye.
    pub author_id: Option<String>,
    /// Nombre visible.
    pub name: String,
}

impl Requester {
    fn key(&self) -> RequesterKey {
        let identity = match &self.author_id {
            Some(id) => format!("id:{id}"),
            None => format!("name:{}", self.name.to_lowercase()),
        };
        RequesterKey {
            platform: self.platform,
            identity,
        }
    }
}

/// Identidad de quien pide, usada para contar sus canciones y su enfriamiento.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct RequesterKey {
    platform: Platform,
    identity: String,
}

/// Una pista en la cola, con quien la pidió. Sin `requester` es una pista del propio streamer
/// (por ejemplo, de una playlist), que no cuenta para los límites por usuario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueEntry {
    /// La pista.
    pub track: Track,
    /// Quién la pidió desde el chat, si fue así.
    pub requester: Option<Requester>,
}

/// Cómo terminó una pista que sonó.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayOutcome {
    /// Sonó hasta el final.
    Finished,
    /// Se saltó.
    Skipped,
    /// No se pudo abrir o reproducir.
    Failed,
}

/// Qué pasa cuando una pista termina de sonar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RepeatMode {
    /// Nada: suena la siguiente de la cola.
    #[default]
    Off,
    /// La pista vuelve al final de la cola, así que la cola da vueltas.
    All,
    /// La misma pista suena otra vez.
    One,
}

impl RepeatMode {
    /// El modo que sigue al pulsar el botón de repetir: no repetir, repetir la cola, repetir una.
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }
}

/// Una pista que ya salió de la cola, con su resultado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    /// La pista y quien la pidió.
    pub entry: QueueEntry,
    /// Cómo terminó.
    pub outcome: PlayOutcome,
    /// Cuándo terminó.
    pub finished_at: Timestamp,
}

/// Límites de la cola, ya en las unidades con que se comparan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicLimits {
    /// Pistas que pueden esperar a la vez, sin contar la que suena.
    pub max_queue_size: usize,
    /// Pistas de una misma persona entre las que esperan y la que suena.
    pub max_user_songs: usize,
    /// Espera entre dos peticiones de una misma persona; cero la desactiva.
    pub user_cooldown: Duration,
    /// Duración máxima de una pista pedida desde el chat.
    pub max_song_duration: Duration,
}

impl From<&MusicSettings> for MusicLimits {
    fn from(settings: &MusicSettings) -> Self {
        Self {
            max_queue_size: settings.max_queue_size,
            max_user_songs: settings.max_user_songs,
            user_cooldown: Duration::from_secs(settings.user_cooldown_seconds),
            max_song_duration: Duration::from_secs(
                settings.max_song_duration_minutes.saturating_mul(60),
            ),
        }
    }
}

/// Motivo por el que la cola no acepta una pista.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnqueueError {
    /// Ya esperan tantas pistas como permite el límite.
    QueueFull {
        /// Máximo de pistas en espera.
        max: usize,
    },
    /// Quien pide lo hizo hace poco.
    Cooldown {
        /// Tiempo que falta para poder pedir otra.
        remaining: Duration,
    },
    /// Quien pide ya tiene el máximo de pistas entre las que esperan y la que suena.
    UserLimit {
        /// Máximo de pistas por persona.
        max: usize,
    },
    /// La pista dura más de lo permitido.
    TooLong {
        /// Duración máxima admitida.
        max: Duration,
    },
    /// La pista no tiene duración, como un directo.
    UnknownDuration,
}

impl fmt::Display for EnqueueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::QueueFull { max } => write!(f, "la cola está llena ({max} pistas)"),
            Self::Cooldown { remaining } => {
                write!(
                    f,
                    "hay que esperar {} s para pedir otra",
                    remaining.as_secs().max(1)
                )
            }
            Self::UserLimit { max } => write!(f, "ya tienes {max} pistas en la cola"),
            Self::TooLong { max } => {
                write!(f, "la pista dura más de {} minutos", max.as_secs() / 60)
            }
            Self::UnknownDuration => f.write_str("la pista no tiene duración conocida"),
        }
    }
}

impl Error for EnqueueError {}

/// Cola de música: la pista que suena, las que esperan, el enfriamiento de cada persona y el
/// historial reciente. Es lógica pura, sin reloj propio: quien la usa pasa el instante en cada
/// llamada, y se prueba sin red ni disco.
#[derive(Debug, Clone)]
pub struct MusicQueue {
    limits: MusicLimits,
    current: Option<QueueEntry>,
    upcoming: VecDeque<QueueEntry>,
    last_request: HashMap<RequesterKey, Timestamp>,
    history: VecDeque<HistoryEntry>,
    shuffle: bool,
    repeat: RepeatMode,
}

impl MusicQueue {
    /// Crea una cola vacía con esos límites.
    pub fn new(limits: MusicLimits) -> Self {
        Self {
            limits,
            current: None,
            upcoming: VecDeque::new(),
            last_request: HashMap::new(),
            history: VecDeque::new(),
            shuffle: false,
            repeat: RepeatMode::Off,
        }
    }

    /// Los límites con que se creó la cola.
    pub fn limits(&self) -> &MusicLimits {
        &self.limits
    }

    /// Comprueba, antes de buscar la pista, lo que no depende de ella: que haya sitio, que no
    /// esté en enfriamiento y que no tenga ya el máximo. Evita una búsqueda en la red que luego
    /// se tiraría; [`MusicQueue::enqueue`] repite todo, porque entre una cosa y otra pueden
    /// entrar más peticiones.
    pub fn check_request(&self, requester: &Requester, now: Timestamp) -> Result<(), EnqueueError> {
        self.check_room()?;
        self.check_requester(requester, now)
    }

    /// Añade la pista al final y devuelve su posición entre las que esperan, desde 1.
    ///
    /// Comprueba, en este orden: sitio en la cola, enfriamiento, límite por persona y duración
    /// máxima. Las peticiones de un espectador pasan por todo; una pista sin `requester` (del
    /// propio streamer) solo exige sitio y duración conocida. El enfriamiento de quien pide se
    /// anota aquí, al aceptarla, así que una petición que falla antes no lo gasta.
    pub fn enqueue(
        &mut self,
        track: Track,
        requester: Option<Requester>,
        now: Timestamp,
    ) -> Result<usize, EnqueueError> {
        self.check_room()?;
        if let Some(requester) = &requester {
            self.check_requester(requester, now)?;
            self.check_duration(&track)?;
        } else if track.duration.is_zero() {
            return Err(EnqueueError::UnknownDuration);
        }
        if let Some(requester) = &requester {
            self.note_request(requester.key(), now);
        }
        self.upcoming.push_back(QueueEntry { track, requester });
        Ok(self.upcoming.len())
    }

    /// Devuelve a la cola, al arrancar, las pistas que quedaron guardadas, en su orden y con quien
    /// las pidió. No aplica enfriamientos ni límites por persona, que ya se cumplieron al pedirlas,
    /// y se queda en `max_queue_size` pistas: devuelve cuántas entraron.
    pub fn restore(&mut self, entries: impl IntoIterator<Item = QueueEntry>) -> usize {
        let room = self
            .limits
            .max_queue_size
            .saturating_sub(self.upcoming.len());
        let before = self.upcoming.len();
        self.upcoming.extend(entries.into_iter().take(room));
        self.upcoming.len() - before
    }

    /// Pone pistas del streamer al frente de la cola, en su orden, para que suenen antes que las
    /// que ya esperan. Como las del streamer, no gastan enfriamientos ni límites por persona; solo
    /// respetan `max_queue_size`. Devuelve cuántas entraron.
    pub fn enqueue_front(&mut self, tracks: impl IntoIterator<Item = Track>) -> usize {
        let room = self
            .limits
            .max_queue_size
            .saturating_sub(self.upcoming.len());
        let taken: Vec<Track> = tracks.into_iter().take(room).collect();
        let count = taken.len();
        for track in taken.into_iter().rev() {
            self.upcoming.push_front(QueueEntry {
                track,
                requester: None,
            });
        }
        count
    }

    /// Pone la siguiente pista como la que suena y la devuelve. Devuelve `None` si no espera
    /// ninguna o si todavía suena una: hay que cerrarla antes con [`MusicQueue::finish_current`].
    pub fn start_next(&mut self) -> Option<&QueueEntry> {
        if self.current.is_some() {
            return None;
        }
        self.current = self.upcoming.pop_front();
        self.current.as_ref()
    }

    /// Cierra la pista que suena, la guarda en el historial con su resultado y la devuelve.
    /// Devuelve `None` si no sonaba ninguna.
    pub fn finish_current(
        &mut self,
        outcome: PlayOutcome,
        now: Timestamp,
    ) -> Option<&HistoryEntry> {
        let entry = self.current.take()?;
        self.history.push_front(HistoryEntry {
            entry,
            outcome,
            finished_at: now,
        });
        self.history.truncate(HISTORY_LIMIT);
        self.history.front()
    }

    /// Si la siguiente pista se elige al azar entre las que esperan.
    pub fn shuffle(&self) -> bool {
        self.shuffle
    }

    /// Activa o apaga el modo aleatorio. No reordena nada por sí solo: quien lo usa llama a
    /// [`MusicQueue::shuffle_next`] para que la siguiente ya sea una al azar.
    pub fn set_shuffle(&mut self, shuffle: bool) {
        self.shuffle = shuffle;
    }

    /// Qué pasa cuando una pista termina de sonar.
    pub fn repeat(&self) -> RepeatMode {
        self.repeat
    }

    /// Cambia el modo de repetición.
    pub fn set_repeat(&mut self, repeat: RepeatMode) {
        self.repeat = repeat;
    }

    /// Con el modo aleatorio activo, lleva al frente una pista al azar de las que esperan, para
    /// que [`MusicQueue::peek_next`] diga la que de verdad sonará. `pick(n)` da un índice menor
    /// que `n`; la cola no tiene azar propio para no depender de nada externo. Sin el modo
    /// aleatorio, o con menos de dos pistas, no hace nada.
    pub fn shuffle_next(&mut self, pick: impl FnOnce(usize) -> usize) {
        let len = self.upcoming.len();
        if self.shuffle && len > 1 {
            self.upcoming.swap(0, pick(len).min(len - 1));
        }
    }

    /// Si el modo de repetición lo pide, devuelve a la cola la pista que acaba de sonar entera:
    /// al frente con [`RepeatMode::One`], al final con [`RepeatMode::All`] (si hay sitio). No
    /// aplica enfriamientos ni límites por persona, que ya se cumplieron al pedirla. Devuelve si
    /// la volvió a poner.
    pub fn repeat_finished(&mut self, entry: &QueueEntry) -> bool {
        match self.repeat {
            RepeatMode::Off => false,
            RepeatMode::One => {
                self.upcoming.push_front(entry.clone());
                true
            }
            RepeatMode::All => {
                if self.upcoming.len() >= self.limits.max_queue_size {
                    return false;
                }
                self.upcoming.push_back(entry.clone());
                true
            }
        }
    }

    /// Pone al frente de la cola la última pista que sonó (sin contar las que fallaron) y la
    /// quita del historial, para que pulsar «anterior» varias veces vaya retrocediendo. Devuelve
    /// `false` si no hay ninguna o si la cola está llena.
    pub fn go_back(&mut self) -> bool {
        if self.upcoming.len() >= self.limits.max_queue_size {
            return false;
        }
        let Some(index) = self
            .history
            .iter()
            .position(|item| item.outcome != PlayOutcome::Failed)
        else {
            return false;
        };
        let Some(item) = self.history.remove(index) else {
            return false;
        };
        self.upcoming.push_front(item.entry);
        true
    }

    /// Quita la pista que suena sin dejarla en el historial. Devuelve si sonaba alguna.
    pub fn discard_current(&mut self) -> bool {
        self.current.take().is_some()
    }

    /// La pista que suena.
    pub fn current(&self) -> Option<&QueueEntry> {
        self.current.as_ref()
    }

    /// La que sonará después, para ir abriéndola mientras suena la actual.
    pub fn peek_next(&self) -> Option<&QueueEntry> {
        self.upcoming.front()
    }

    /// Las pistas que esperan, por orden.
    pub fn upcoming(&self) -> impl Iterator<Item = &QueueEntry> {
        self.upcoming.iter()
    }

    /// Cuántas pistas esperan, sin contar la que suena.
    pub fn upcoming_len(&self) -> usize {
        self.upcoming.len()
    }

    /// Verdadero si no suena nada ni espera nada.
    pub fn is_idle(&self) -> bool {
        self.current.is_none() && self.upcoming.is_empty()
    }

    /// La pista que espera en esa posición, contada desde 1.
    pub fn entry_at(&self, position: usize) -> Option<&QueueEntry> {
        self.upcoming.get(position.checked_sub(1)?)
    }

    /// Quita la pista que espera en `position` (desde 1) si sigue siendo `id`. La cola avanza sola,
    /// así que una orden dada sobre una lista vieja no debe tocar otra pista.
    pub fn remove_at(&mut self, position: usize, id: &VideoId) -> Option<QueueEntry> {
        let index = position.checked_sub(1)?;
        if self.upcoming.get(index)?.track.id != *id {
            return None;
        }
        self.upcoming.remove(index)
    }

    /// Lleva la pista que espera en `from` a la posición `to` (ambas desde 1) si en `from` sigue
    /// `id`. Un `to` mayor que la cola la deja al final. Devuelve si se movió.
    pub fn move_entry(&mut self, from: usize, id: &VideoId, to: usize) -> bool {
        if to == 0 || from == to {
            return false;
        }
        let Some(entry) = self.remove_at(from, id) else {
            return false;
        };
        let index = (to - 1).min(self.upcoming.len());
        self.upcoming.insert(index, entry);
        true
    }

    /// Las posiciones, desde 1, de las pistas que esperan y pidió esa persona.
    pub fn positions_of(&self, requester: &Requester) -> Vec<usize> {
        let key = requester.key();
        self.upcoming
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.requester.as_ref().map(Requester::key) == Some(key.clone()))
            .map(|(index, _)| index + 1)
            .collect()
    }

    /// El historial reciente, de la más nueva a la más antigua.
    pub fn history(&self) -> impl Iterator<Item = &HistoryEntry> {
        self.history.iter()
    }

    fn check_room(&self) -> Result<(), EnqueueError> {
        if self.upcoming.len() >= self.limits.max_queue_size {
            return Err(EnqueueError::QueueFull {
                max: self.limits.max_queue_size,
            });
        }
        Ok(())
    }

    fn check_requester(&self, requester: &Requester, now: Timestamp) -> Result<(), EnqueueError> {
        let key = requester.key();
        if let Some(remaining) = self.cooldown_remaining(&key, now) {
            return Err(EnqueueError::Cooldown { remaining });
        }
        if self.songs_of(&key) >= self.limits.max_user_songs {
            return Err(EnqueueError::UserLimit {
                max: self.limits.max_user_songs,
            });
        }
        Ok(())
    }

    fn check_duration(&self, track: &Track) -> Result<(), EnqueueError> {
        if track.duration.is_zero() {
            return Err(EnqueueError::UnknownDuration);
        }
        if track.duration > self.limits.max_song_duration {
            return Err(EnqueueError::TooLong {
                max: self.limits.max_song_duration,
            });
        }
        Ok(())
    }

    /// Tiempo que falta para que acabe el enfriamiento de esa persona. Si el reloj retrocedió
    /// respecto a su última petición no hay enfriamiento, para no bloquearla hasta que lo alcance.
    fn cooldown_remaining(&self, key: &RequesterKey, now: Timestamp) -> Option<Duration> {
        let last = self.last_request.get(key)?;
        let cooldown_ms = duration_ms(self.limits.user_cooldown);
        let elapsed_ms = now.as_unix_ms().saturating_sub(last.as_unix_ms());
        if elapsed_ms < 0 || elapsed_ms >= cooldown_ms {
            return None;
        }
        u64::try_from(cooldown_ms - elapsed_ms)
            .ok()
            .map(Duration::from_millis)
    }

    /// Pistas de esa persona entre las que esperan y la que suena.
    fn songs_of(&self, key: &RequesterKey) -> usize {
        self.upcoming
            .iter()
            .chain(self.current.iter())
            .filter(|entry| entry.requester.as_ref().map(Requester::key).as_ref() == Some(key))
            .count()
    }

    /// Anota la petición y descarta los enfriamientos ya vencidos, para que el mapa no crezca con
    /// cada espectador que alguna vez pidió algo.
    fn note_request(&mut self, key: RequesterKey, now: Timestamp) {
        let cooldown_ms = duration_ms(self.limits.user_cooldown);
        if cooldown_ms == 0 {
            return;
        }
        self.last_request.retain(|_, last| {
            let elapsed_ms = now.as_unix_ms().saturating_sub(last.as_unix_ms());
            (0..cooldown_ms).contains(&elapsed_ms)
        });
        self.last_request.insert(key, now);
    }
}

fn duration_ms(duration: Duration) -> i64 {
    i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
}

/// Decide si la primera palabra de una petición es un enlace y no parte de una búsqueda. Lleva
/// esquema, o empieza por `www.`, o su host (lo anterior a `/`, `?` o `#`) tiene un punto y solo
/// caracteres de nombre de host: así `AC/DC` o `Mr. Brightside` siguen siendo búsquedas.
fn looks_like_link(word: &str) -> bool {
    if word.contains("://") || starts_with_ignore_case(word, "www.") {
        return true;
    }
    match word.find(['/', '?', '#']) {
        Some(end) => is_host_like(&word[..end]),
        None => false,
    }
}

fn is_host_like(host: &str) -> bool {
    host.contains('.')
        && !host.ends_with('.')
        && host
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-')
}

fn starts_with_ignore_case(text: &str, prefix: &str) -> bool {
    text.get(..prefix.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
}

/// Reduce un enlace a un [`VideoId`] o lo rechaza. Solo hay `http` y `https`, sin usuario ni
/// puerto, con un host de la lista, y el identificador sale de la ruta o del parámetro `v`.
fn parse_link(link: &str) -> Result<VideoId, QueryError> {
    let rest = match link.split_once("://") {
        Some((scheme, rest))
            if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") =>
        {
            rest
        }
        Some(_) => return Err(QueryError::ForeignLink),
        None => link,
    };
    let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, tail) = rest.split_at(host_end);
    let host = host.to_ascii_lowercase();
    if !YOUTUBE_HOSTS.contains(&host.as_str()) {
        return Err(QueryError::ForeignLink);
    }
    let without_fragment = tail.split_once('#').map_or(tail, |(before, _)| before);
    let (path, query) = without_fragment
        .split_once('?')
        .unwrap_or((without_fragment, ""));
    let candidate = if host == "youtu.be" {
        first_segment(path.trim_start_matches('/'))
    } else if path == "/watch" {
        query_param(query, "v").unwrap_or("")
    } else {
        VIDEO_PATH_PREFIXES
            .iter()
            .find_map(|prefix| path.strip_prefix(prefix))
            .map_or("", first_segment)
    };
    VideoId::parse(candidate).ok_or(QueryError::NoVideo)
}

fn first_segment(path: &str) -> &str {
    path.split('/').next().unwrap_or("")
}

fn query_param<'a>(query: &'a str, name: &str) -> Option<&'a str> {
    query.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        (key == name).then_some(value)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "dQw4w9WgXcQ";

    fn video(id: &str) -> Result<MusicQuery, QueryError> {
        Ok(MusicQuery::Video(VideoId::parse(id).expect("id de prueba")))
    }

    fn search(text: &str) -> Result<MusicQuery, QueryError> {
        Ok(MusicQuery::Search(text.to_owned()))
    }

    // --- identificador de vídeo ---

    #[test]
    fn un_identificador_son_once_caracteres_validos() {
        assert!(VideoId::parse(ID).is_some());
        assert!(VideoId::parse("a-b_C-d_E-f").is_some());
        assert!(VideoId::parse("").is_none());
        assert!(VideoId::parse("dQw4w9WgXc").is_none());
        assert!(VideoId::parse("dQw4w9WgXcQQ").is_none());
        assert!(VideoId::parse("dQw4w9WgX/Q").is_none());
        assert!(VideoId::parse("dQw4w9WgX Q").is_none());
        assert!(VideoId::parse("dQw4w9WgXcé").is_none());
    }

    // --- clasificación de la petición ---

    #[test]
    fn una_peticion_vacia_o_de_espacios_se_rechaza() {
        assert_eq!(classify_music_query(""), Err(QueryError::Empty));
        assert_eq!(classify_music_query("  \t\n "), Err(QueryError::Empty));
    }

    #[test]
    fn una_busqueda_reduce_los_espacios_a_uno() {
        assert_eq!(
            classify_music_query("  daft   punk\taround the world "),
            search("daft punk around the world")
        );
    }

    #[test]
    fn una_busqueda_con_barra_o_punto_sigue_siendo_busqueda() {
        assert_eq!(classify_music_query("AC/DC"), search("AC/DC"));
        assert_eq!(
            classify_music_query("AC/DC. Back in Black"),
            search("AC/DC. Back in Black")
        );
        assert_eq!(
            classify_music_query("Mr. Brightside"),
            search("Mr. Brightside")
        );
        assert_eq!(classify_music_query("U2."), search("U2."));
        assert_eq!(classify_music_query("youtube.com"), search("youtube.com"));
    }

    #[test]
    fn una_busqueda_admite_texto_que_no_es_ascii() {
        assert_eq!(
            classify_music_query("canción ñandú"),
            search("canción ñandú")
        );
    }

    #[test]
    fn una_busqueda_demasiado_larga_se_rechaza_y_la_justa_pasa() {
        let justa = "a".repeat(MAX_QUERY_CHARS);
        assert_eq!(classify_music_query(&justa), search(&justa));
        let larga = "a".repeat(MAX_QUERY_CHARS + 1);
        assert_eq!(
            classify_music_query(&larga),
            Err(QueryError::TooLong {
                max: MAX_QUERY_CHARS
            })
        );
        // Se cuentan caracteres, no bytes.
        let acentos = "é".repeat(MAX_QUERY_CHARS);
        assert_eq!(classify_music_query(&acentos), search(&acentos));
    }

    #[test]
    fn un_caracter_de_control_que_no_es_espacio_se_rechaza() {
        assert_eq!(
            classify_music_query("hola\u{0}mundo"),
            Err(QueryError::InvalidCharacters)
        );
        assert_eq!(
            classify_music_query("\u{1b}[31mrojo"),
            Err(QueryError::InvalidCharacters)
        );
    }

    #[test]
    fn los_enlaces_de_video_de_youtube_se_reducen_al_identificador() {
        let casos = [
            format!("https://www.youtube.com/watch?v={ID}"),
            format!("http://youtube.com/watch?v={ID}"),
            format!("https://m.youtube.com/watch?v={ID}"),
            format!("https://music.youtube.com/watch?v={ID}"),
            format!("https://youtu.be/{ID}"),
            format!("https://youtu.be/{ID}?t=42"),
            format!("https://www.youtube.com/shorts/{ID}"),
            format!("https://www.youtube.com/embed/{ID}"),
            format!("https://www.youtube-nocookie.com/embed/{ID}"),
            format!("https://www.youtube.com/live/{ID}?feature=share"),
            format!("youtu.be/{ID}"),
            format!("www.youtube.com/watch?v={ID}"),
            format!("youtube.com/watch?v={ID}"),
            format!("HTTPS://WWW.YOUTUBE.COM/watch?v={ID}"),
            format!("https://www.youtube.com/watch?v={ID}#t=10"),
        ];
        for caso in casos {
            assert_eq!(classify_music_query(&caso), video(ID), "{caso}");
        }
    }

    #[test]
    fn el_parametro_v_se_encuentra_entre_otros() {
        assert_eq!(
            classify_music_query(&format!(
                "https://www.youtube.com/watch?list=PLabc&index=2&v={ID}&t=5"
            )),
            video(ID)
        );
    }

    #[test]
    fn del_enlace_solo_se_conserva_el_identificador_y_se_ignora_el_resto_del_texto() {
        assert_eq!(
            classify_music_query(&format!("https://youtu.be/{ID} porfa, esta es buenísima")),
            video(ID)
        );
    }

    #[test]
    fn un_enlace_de_otro_sitio_se_rechaza() {
        let casos = [
            "https://example.com/watch?v=dQw4w9WgXcQ",
            "https://vimeo.com/123456",
            "www.google.com",
            "https://youtube.com.example.com/watch?v=dQw4w9WgXcQ",
            "https://example.com/?u=youtube.com/watch?v=dQw4w9WgXcQ",
            "https://notyoutube.com/watch?v=dQw4w9WgXcQ",
            "https://youtu.be.example.com/dQw4w9WgXcQ",
            "https://www.youtube.com.example.com/embed/dQw4w9WgXcQ",
        ];
        for caso in casos {
            assert_eq!(
                classify_music_query(caso),
                Err(QueryError::ForeignLink),
                "{caso}"
            );
        }
    }

    #[test]
    fn un_enlace_con_usuario_puerto_o_esquema_ajeno_se_rechaza() {
        let casos = [
            "https://youtube.com@example.com/watch?v=dQw4w9WgXcQ",
            "https://www.youtube.com:8080/watch?v=dQw4w9WgXcQ",
            "https://www.youtube.com\\@example.com/watch?v=dQw4w9WgXcQ",
            "ftp://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "file:///etc/passwd",
            "javascript://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "http://127.0.0.1/watch?v=dQw4w9WgXcQ",
            "http://localhost/",
            "https://www.you\u{0442}ube.com/watch?v=dQw4w9WgXcQ",
        ];
        for caso in casos {
            assert_eq!(
                classify_music_query(caso),
                Err(QueryError::ForeignLink),
                "{caso}"
            );
        }
    }

    #[test]
    fn un_enlace_de_youtube_sin_video_valido_se_rechaza() {
        let casos = [
            "https://www.youtube.com/playlist?list=PLabc",
            "https://www.youtube.com/",
            "https://www.youtube.com/watch",
            "https://www.youtube.com/watch?v=",
            "https://www.youtube.com/watch?v=corto",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQQ",
            "https://www.youtube.com/watch?v=dQw4w9WgXc%20",
            "https://www.youtube.com/watch/dQw4w9WgXcQ",
            "https://www.youtube.com/@canal",
            "https://youtu.be/",
            "https://youtu.be/corto",
            "https://www.youtube.com/shorts/",
            "https://www.youtube.com/user/alguien",
        ];
        for caso in casos {
            assert_eq!(
                classify_music_query(caso),
                Err(QueryError::NoVideo),
                "{caso}"
            );
        }
    }

    // --- límites de la cola ---

    fn limits() -> MusicLimits {
        MusicLimits {
            max_queue_size: 3,
            max_user_songs: 2,
            user_cooldown: Duration::from_secs(30),
            max_song_duration: Duration::from_secs(10 * 60),
        }
    }

    fn at(seconds: i64) -> Timestamp {
        Timestamp::from_unix_ms(1_000_000 + seconds * 1_000)
    }

    fn track(id: &str, seconds: u64) -> Track {
        Track {
            id: VideoId::parse(id).expect("id de prueba"),
            title: format!("título {id}"),
            artist: "artista".into(),
            duration: Duration::from_secs(seconds),
            thumbnail: None,
        }
    }

    fn user(name: &str) -> Requester {
        Requester {
            platform: Platform::Twitch,
            author_id: Some(format!("id-{name}")),
            name: name.into(),
        }
    }

    const A: &str = "AAAAAAAAAAA";
    const B: &str = "BBBBBBBBBBB";
    const C: &str = "CCCCCCCCCCC";
    const D: &str = "DDDDDDDDDDD";

    fn queue() -> MusicQueue {
        MusicQueue::new(limits())
    }

    #[test]
    fn las_pistas_al_frente_suenan_antes_en_su_orden_y_respetan_el_tamano() {
        let mut queue = queue();
        queue.enqueue(track(C, 100), None, at(0)).unwrap();
        assert_eq!(queue.enqueue_front([track(A, 100), track(B, 100)]), 2);
        let order: Vec<&str> = queue.upcoming().map(|e| e.track.id.as_str()).collect();
        assert_eq!(order, [A, B, C]);
        assert!(queue.upcoming().take(2).all(|e| e.requester.is_none()));
        assert_eq!(
            queue.enqueue_front([track(A, 100)]),
            0,
            "la cola de prueba admite 3 y está llena"
        );
    }

    #[test]
    fn restaurar_devuelve_las_pistas_guardadas_sin_gastar_enfriamientos_y_respeta_el_tamano() {
        let mut queue = queue();
        let saved: Vec<QueueEntry> = [A, B, C, "DDDDDDDDDDD"]
            .into_iter()
            .map(|id| QueueEntry {
                track: track(id, 100),
                requester: Some(user("ana")),
            })
            .collect();
        assert_eq!(queue.restore(saved), 3, "el límite de la cola es 3");
        assert_eq!(queue.upcoming_len(), 3);
        assert_eq!(queue.positions_of(&user("ana")), [1, 2, 3]);
        assert!(
            queue.check_request(&user("ana"), at(0)).is_err(),
            "la cola restaurada está llena"
        );
    }

    #[test]
    fn las_pistas_se_encolan_en_orden_y_la_posicion_empieza_en_uno() {
        let mut queue = queue();
        assert_eq!(
            queue.enqueue(track(A, 100), Some(user("ana")), at(0)),
            Ok(1)
        );
        assert_eq!(
            queue.enqueue(track(B, 100), Some(user("luis")), at(0)),
            Ok(2)
        );
        let ids: Vec<_> = queue.upcoming().map(|e| e.track.id.as_str()).collect();
        assert_eq!(ids, [A, B]);
        assert_eq!(queue.upcoming_len(), 2);
        assert_eq!(queue.entry_at(2).map(|e| e.track.id.as_str()), Some(B));
        assert!(queue.entry_at(0).is_none());
        assert!(queue.entry_at(3).is_none());
    }

    #[test]
    fn con_la_cola_llena_se_rechaza_antes_que_cualquier_otra_cosa() {
        let mut queue = queue();
        for (id, name) in [(A, "ana"), (B, "luis"), (C, "eva")] {
            queue
                .enqueue(track(id, 100), Some(user(name)), at(0))
                .unwrap();
        }
        // Aunque además supere la duración, el primer fallo es el de la cola llena.
        assert_eq!(
            queue.enqueue(track(D, 99_999), Some(user("pepe")), at(0)),
            Err(EnqueueError::QueueFull { max: 3 })
        );
        assert_eq!(
            queue.check_request(&user("pepe"), at(0)),
            Err(EnqueueError::QueueFull { max: 3 })
        );
        assert_eq!(queue.upcoming_len(), 3);
    }

    #[test]
    fn el_enfriamiento_bloquea_hasta_que_pasa_y_dice_cuanto_falta() {
        let mut queue = queue();
        queue
            .enqueue(track(A, 100), Some(user("ana")), at(0))
            .unwrap();
        assert_eq!(
            queue.enqueue(track(B, 100), Some(user("ana")), at(10)),
            Err(EnqueueError::Cooldown {
                remaining: Duration::from_secs(20)
            })
        );
        assert_eq!(
            queue.check_request(&user("ana"), at(29)),
            Err(EnqueueError::Cooldown {
                remaining: Duration::from_secs(1)
            })
        );
        assert_eq!(queue.check_request(&user("ana"), at(30)), Ok(()));
        assert_eq!(
            queue.enqueue(track(B, 100), Some(user("ana")), at(30)),
            Ok(2)
        );
        // Otra persona no tiene enfriamiento.
        assert_eq!(queue.check_request(&user("luis"), at(1)), Ok(()));
    }

    #[test]
    fn un_cooldown_de_cero_lo_desactiva() {
        let mut queue = MusicQueue::new(MusicLimits {
            user_cooldown: Duration::ZERO,
            ..limits()
        });
        queue
            .enqueue(track(A, 100), Some(user("ana")), at(0))
            .unwrap();
        assert_eq!(
            queue.enqueue(track(B, 100), Some(user("ana")), at(0)),
            Ok(2)
        );
    }

    #[test]
    fn el_limite_por_persona_cuenta_las_que_esperan_y_la_que_suena() {
        let mut queue = MusicQueue::new(MusicLimits {
            user_cooldown: Duration::ZERO,
            ..limits()
        });
        queue
            .enqueue(track(A, 100), Some(user("ana")), at(0))
            .unwrap();
        queue.start_next().unwrap();
        queue
            .enqueue(track(B, 100), Some(user("ana")), at(0))
            .unwrap();
        // Una suena y otra espera: ya tiene las dos permitidas.
        assert_eq!(
            queue.enqueue(track(C, 100), Some(user("ana")), at(0)),
            Err(EnqueueError::UserLimit { max: 2 })
        );
        // Al terminar la que sonaba, puede pedir otra.
        queue.finish_current(PlayOutcome::Finished, at(1)).unwrap();
        assert_eq!(
            queue.enqueue(track(C, 100), Some(user("ana")), at(1)),
            Ok(2)
        );
    }

    #[test]
    fn la_duracion_maxima_se_comprueba_y_la_justa_pasa() {
        let mut queue = queue();
        assert_eq!(
            queue.enqueue(track(A, 10 * 60 + 1), Some(user("ana")), at(0)),
            Err(EnqueueError::TooLong {
                max: Duration::from_secs(600)
            })
        );
        assert_eq!(
            queue.enqueue(track(A, 10 * 60), Some(user("ana")), at(0)),
            Ok(1)
        );
    }

    #[test]
    fn una_pista_sin_duracion_se_rechaza_para_todos() {
        let mut queue = queue();
        assert_eq!(
            queue.enqueue(track(A, 0), Some(user("ana")), at(0)),
            Err(EnqueueError::UnknownDuration)
        );
        assert_eq!(
            queue.enqueue(track(A, 0), None, at(0)),
            Err(EnqueueError::UnknownDuration)
        );
        assert_eq!(queue.upcoming_len(), 0);
    }

    #[test]
    fn una_peticion_que_falla_no_gasta_el_enfriamiento() {
        let mut queue = queue();
        // Falla por duración: no queda enfriamiento.
        assert!(
            queue
                .enqueue(track(A, 99_999), Some(user("ana")), at(0))
                .is_err()
        );
        assert_eq!(
            queue.enqueue(track(A, 100), Some(user("ana")), at(1)),
            Ok(1)
        );
    }

    #[test]
    fn dos_peticiones_que_pasaron_la_comprobacion_previa_no_se_cuelan_las_dos() {
        let mut queue = queue();
        let ana = user("ana");
        // Las dos pasan `check_request` antes de que ninguna se encole, como al buscar en la red.
        assert_eq!(queue.check_request(&ana, at(0)), Ok(()));
        assert_eq!(queue.check_request(&ana, at(0)), Ok(()));
        assert_eq!(
            queue.enqueue(track(A, 100), Some(ana.clone()), at(0)),
            Ok(1)
        );
        assert!(matches!(
            queue.enqueue(track(B, 100), Some(ana), at(0)),
            Err(EnqueueError::Cooldown { .. })
        ));
    }

    #[test]
    fn las_pistas_del_streamer_solo_exigen_sitio() {
        let mut queue = MusicQueue::new(MusicLimits {
            max_queue_size: 3,
            max_user_songs: 1,
            user_cooldown: Duration::from_secs(60),
            max_song_duration: Duration::from_secs(60),
        });
        // Más largas que el máximo, varias seguidas y sin enfriamiento.
        for (index, id) in [A, B, C].into_iter().enumerate() {
            assert_eq!(queue.enqueue(track(id, 3_600), None, at(0)), Ok(index + 1));
        }
        assert_eq!(
            queue.enqueue(track(D, 100), None, at(0)),
            Err(EnqueueError::QueueFull { max: 3 })
        );
    }

    #[test]
    fn las_pistas_del_streamer_no_cuentan_para_ninguna_persona() {
        let mut queue = queue();
        queue.enqueue(track(A, 100), None, at(0)).unwrap();
        queue.enqueue(track(B, 100), None, at(0)).unwrap();
        assert_eq!(
            queue.enqueue(track(C, 100), Some(user("ana")), at(0)),
            Ok(3)
        );
    }

    #[test]
    fn la_misma_persona_se_reconoce_por_id_o_por_nombre_sin_mayusculas() {
        let mut queue = queue();
        let con_id = Requester {
            platform: Platform::Kick,
            author_id: Some("42".into()),
            name: "Ana".into(),
        };
        queue
            .enqueue(track(A, 100), Some(con_id.clone()), at(0))
            .unwrap();
        // Cambia de nombre pero el id es el mismo: sigue en enfriamiento.
        let renombrada = Requester {
            name: "AnaNueva".into(),
            ..con_id
        };
        assert!(matches!(
            queue.check_request(&renombrada, at(1)),
            Err(EnqueueError::Cooldown { .. })
        ));
        // Sin id se compara el nombre sin distinguir mayúsculas.
        let sin_id = |name: &str| Requester {
            platform: Platform::Kick,
            author_id: None,
            name: name.into(),
        };
        queue
            .enqueue(track(B, 100), Some(sin_id("Luis")), at(0))
            .unwrap();
        assert!(matches!(
            queue.check_request(&sin_id("LUIS"), at(1)),
            Err(EnqueueError::Cooldown { .. })
        ));
        // Misma id en otra plataforma es otra persona.
        let en_twitch = Requester {
            platform: Platform::Twitch,
            author_id: Some("42".into()),
            name: "Ana".into(),
        };
        assert_eq!(queue.check_request(&en_twitch, at(1)), Ok(()));
    }

    #[test]
    fn si_el_reloj_retrocede_no_se_bloquea_a_nadie() {
        let mut queue = queue();
        queue
            .enqueue(track(A, 100), Some(user("ana")), at(100))
            .unwrap();
        assert_eq!(queue.check_request(&user("ana"), at(0)), Ok(()));
    }

    #[test]
    fn los_enfriamientos_vencidos_se_descartan_al_anotar_otro() {
        let mut queue = MusicQueue::new(MusicLimits {
            max_queue_size: 50,
            max_user_songs: 50,
            ..limits()
        });
        for index in 0..10 {
            queue
                .enqueue(track(A, 100), Some(user(&format!("u{index}"))), at(0))
                .unwrap();
        }
        assert_eq!(queue.last_request.len(), 10);
        queue
            .enqueue(track(B, 100), Some(user("nuevo")), at(1_000))
            .unwrap();
        assert_eq!(queue.last_request.len(), 1);
    }

    // --- reproducción, posiciones e historial ---

    #[test]
    fn start_next_pasa_la_siguiente_a_actual_y_no_pisa_la_que_suena() {
        let mut queue = queue();
        assert!(queue.is_idle());
        assert!(queue.start_next().is_none());
        queue.enqueue(track(A, 100), None, at(0)).unwrap();
        queue.enqueue(track(B, 100), None, at(0)).unwrap();
        assert!(!queue.is_idle());
        assert_eq!(queue.peek_next().map(|e| e.track.id.as_str()), Some(A));
        assert_eq!(queue.start_next().map(|e| e.track.id.as_str()), Some(A));
        assert_eq!(queue.current().map(|e| e.track.id.as_str()), Some(A));
        assert_eq!(queue.peek_next().map(|e| e.track.id.as_str()), Some(B));
        // Mientras suena una, no se arranca otra.
        assert!(queue.start_next().is_none());
        assert_eq!(queue.current().map(|e| e.track.id.as_str()), Some(A));
        assert_eq!(queue.upcoming_len(), 1);
    }

    #[test]
    fn al_cerrar_la_pista_queda_en_el_historial_con_su_resultado() {
        let mut queue = queue();
        assert!(queue.finish_current(PlayOutcome::Finished, at(0)).is_none());
        queue
            .enqueue(track(A, 100), Some(user("ana")), at(0))
            .unwrap();
        queue.enqueue(track(B, 100), None, at(0)).unwrap();
        queue.start_next().unwrap();
        let hecha = queue.finish_current(PlayOutcome::Skipped, at(5)).unwrap();
        assert_eq!(hecha.outcome, PlayOutcome::Skipped);
        assert_eq!(hecha.finished_at, at(5));
        assert_eq!(hecha.entry.requester, Some(user("ana")));
        assert!(queue.current().is_none());
        queue.start_next().unwrap();
        queue.finish_current(PlayOutcome::Failed, at(9)).unwrap();
        let historial: Vec<_> = queue
            .history()
            .map(|h| (h.entry.track.id.as_str(), h.outcome))
            .collect();
        // La más nueva primero.
        assert_eq!(
            historial,
            [(B, PlayOutcome::Failed), (A, PlayOutcome::Skipped)]
        );
        assert!(queue.is_idle());
    }

    #[test]
    fn el_historial_en_memoria_tiene_tope() {
        let mut queue = MusicQueue::new(MusicLimits {
            max_queue_size: 1,
            ..limits()
        });
        for index in 0..(HISTORY_LIMIT + 5) {
            queue.enqueue(track(A, 100), None, at(0)).unwrap();
            queue.start_next().unwrap();
            let ahora = at(i64::try_from(index).unwrap());
            queue.finish_current(PlayOutcome::Finished, ahora).unwrap();
        }
        assert_eq!(queue.history().count(), HISTORY_LIMIT);
        // Se conservan las más recientes.
        let primera = queue.history().next().unwrap();
        assert_eq!(
            primera.finished_at,
            at(i64::try_from(HISTORY_LIMIT + 4).unwrap())
        );
    }

    #[test]
    fn las_posiciones_de_una_persona_son_las_de_sus_pistas_que_esperan() {
        let mut queue = MusicQueue::new(MusicLimits {
            max_queue_size: 10,
            max_user_songs: 10,
            user_cooldown: Duration::ZERO,
            ..limits()
        });
        queue
            .enqueue(track(A, 100), Some(user("ana")), at(0))
            .unwrap();
        queue
            .enqueue(track(B, 100), Some(user("luis")), at(0))
            .unwrap();
        queue.enqueue(track(C, 100), None, at(0)).unwrap();
        queue
            .enqueue(track(D, 100), Some(user("ana")), at(0))
            .unwrap();
        assert_eq!(queue.positions_of(&user("ana")), [1, 4]);
        assert_eq!(queue.positions_of(&user("luis")), [2]);
        assert!(queue.positions_of(&user("eva")).is_empty());
        // La que ya suena no cuenta como posición.
        queue.start_next().unwrap();
        assert_eq!(queue.positions_of(&user("ana")), [3]);
    }

    // --- límites desde los ajustes ---

    #[test]
    fn los_limites_salen_de_los_ajustes_en_sus_unidades() {
        let settings = MusicSettings {
            max_queue_size: 7,
            max_user_songs: 2,
            user_cooldown_seconds: 45,
            max_song_duration_minutes: 4,
            ..MusicSettings::default()
        };
        assert_eq!(
            MusicLimits::from(&settings),
            MusicLimits {
                max_queue_size: 7,
                max_user_songs: 2,
                user_cooldown: Duration::from_secs(45),
                max_song_duration: Duration::from_secs(240),
            }
        );
    }

    #[test]
    fn los_limites_por_defecto_son_los_del_diseno() {
        let limits = MusicLimits::from(&MusicSettings::default());
        assert_eq!(limits.max_queue_size, 50);
        assert_eq!(limits.max_user_songs, 3);
        assert_eq!(limits.user_cooldown, Duration::from_secs(30));
        assert_eq!(limits.max_song_duration, Duration::from_secs(600));
    }

    #[test]
    fn un_maximo_enorme_de_minutos_no_desborda() {
        let settings = MusicSettings {
            max_song_duration_minutes: u64::MAX,
            ..MusicSettings::default()
        };
        assert_eq!(
            MusicLimits::from(&settings).max_song_duration,
            Duration::from_secs(u64::MAX)
        );
    }

    #[test]
    fn los_errores_se_leen_en_espanol() {
        assert!(
            EnqueueError::QueueFull { max: 3 }
                .to_string()
                .contains("llena")
        );
        assert!(
            EnqueueError::Cooldown {
                remaining: Duration::ZERO
            }
            .to_string()
            .contains("1 s")
        );
        assert!(QueryError::ForeignLink.to_string().contains("YouTube"));
    }

    #[test]
    fn mover_y_quitar_solo_tocan_la_pista_indicada() {
        let mut queue = MusicQueue::new(MusicLimits {
            max_queue_size: 10,
            max_user_songs: 10,
            user_cooldown: Duration::ZERO,
            max_song_duration: Duration::from_secs(600),
        });
        let track = |id: &str| Track {
            id: VideoId::parse(id).unwrap(),
            title: id.to_owned(),
            artist: String::new(),
            duration: Duration::from_secs(60),
            thumbnail: None,
        };
        let (a, b, c) = ("aaaaaaaaaaa", "bbbbbbbbbbb", "ccccccccccc");
        assert_eq!(queue.enqueue_front([track(a), track(b), track(c)]), 3);
        let order = |queue: &MusicQueue| -> Vec<String> {
            queue
                .upcoming()
                .map(|entry| entry.track.title.clone())
                .collect()
        };

        assert!(queue.move_entry(1, &track(a).id, 3));
        assert_eq!(order(&queue), [b, c, a]);
        assert!(queue.move_entry(3, &track(a).id, 1));
        assert_eq!(order(&queue), [a, b, c]);
        assert!(!queue.move_entry(1, &track(b).id, 2), "la lista ya cambió");
        assert!(queue.remove_at(2, &track(a).id).is_none());
        assert!(queue.remove_at(0, &track(a).id).is_none());
        assert!(queue.remove_at(2, &track(b).id).is_some());
        assert_eq!(order(&queue), [a, c]);
    }

    // --- aleatorio, repetir y volver atrás ---

    #[test]
    fn el_aleatorio_lleva_al_frente_la_pista_que_elige_el_azar() {
        let mut queue = queue();
        for id in [A, B, C] {
            queue.enqueue(track(id, 100), None, at(0)).unwrap();
        }
        // Apagado, no mueve nada.
        queue.shuffle_next(|_| 2);
        assert_eq!(queue.peek_next().map(|e| e.track.id.as_str()), Some(A));
        queue.set_shuffle(true);
        queue.shuffle_next(|len| {
            assert_eq!(len, 3);
            2
        });
        assert_eq!(queue.peek_next().map(|e| e.track.id.as_str()), Some(C));
        assert_eq!(queue.upcoming_len(), 3);
        // Un índice fuera de rango se queda en la última.
        queue.shuffle_next(|_| 99);
        assert_eq!(queue.upcoming_len(), 3);
    }

    #[test]
    fn repetir_una_vuelve_a_poner_la_pista_al_frente_con_quien_la_pidio() {
        let mut queue = queue();
        queue
            .enqueue(track(A, 100), Some(user("ana")), at(0))
            .unwrap();
        queue.enqueue(track(B, 100), None, at(0)).unwrap();
        let entry = queue.start_next().cloned().unwrap();
        assert!(!queue.repeat_finished(&entry), "sin repetir no vuelve");
        queue.set_repeat(RepeatMode::One);
        assert!(queue.repeat_finished(&entry));
        let primera = queue.peek_next().unwrap();
        assert_eq!(primera.track.id.as_str(), A);
        assert_eq!(primera.requester, Some(user("ana")));
        assert_eq!(queue.upcoming_len(), 2);
    }

    #[test]
    fn repetir_la_cola_manda_la_pista_al_final_y_respeta_el_tamano() {
        let mut queue = MusicQueue::new(MusicLimits {
            max_queue_size: 2,
            ..limits()
        });
        queue.enqueue(track(A, 100), None, at(0)).unwrap();
        queue.enqueue(track(B, 100), None, at(0)).unwrap();
        let entry = queue.start_next().cloned().unwrap();
        queue.set_repeat(RepeatMode::All);
        assert!(queue.repeat_finished(&entry));
        let order: Vec<&str> = queue.upcoming().map(|e| e.track.id.as_str()).collect();
        assert_eq!(order, [B, A]);
        // Llena: ya no cabe otra.
        assert!(!queue.repeat_finished(&entry));
        assert_eq!(queue.upcoming_len(), 2);
    }

    #[test]
    fn el_boton_de_repetir_recorre_los_tres_modos() {
        assert_eq!(RepeatMode::default(), RepeatMode::Off);
        assert_eq!(RepeatMode::Off.next(), RepeatMode::All);
        assert_eq!(RepeatMode::All.next(), RepeatMode::One);
        assert_eq!(RepeatMode::One.next(), RepeatMode::Off);
    }

    #[test]
    fn volver_atras_retrocede_por_el_historial_sin_contar_las_fallidas() {
        let mut queue = queue();
        assert!(!queue.go_back(), "sin historial no hay a dónde volver");
        for id in [A, B, C] {
            queue.enqueue(track(id, 100), None, at(0)).unwrap();
        }
        queue.start_next().unwrap();
        queue.finish_current(PlayOutcome::Finished, at(1)).unwrap();
        queue.start_next().unwrap();
        queue.finish_current(PlayOutcome::Failed, at(2)).unwrap();
        queue.start_next().unwrap();
        // Suena C; la anterior que sonó de verdad es A (B falló).
        assert!(queue.go_back());
        assert_eq!(queue.peek_next().map(|e| e.track.id.as_str()), Some(A));
        assert_eq!(queue.history().count(), 1, "A salió del historial");
        // Sin más historial que sirva, no vuelve a retroceder.
        assert!(!queue.go_back());
        assert!(queue.discard_current());
        assert!(queue.current().is_none());
        assert_eq!(queue.history().count(), 1, "C no entra al historial");
        assert!(!queue.discard_current());
    }

    #[test]
    fn volver_atras_con_la_cola_llena_no_pierde_la_pista_del_historial() {
        let mut queue = MusicQueue::new(MusicLimits {
            max_queue_size: 1,
            ..limits()
        });
        queue.enqueue(track(A, 100), None, at(0)).unwrap();
        queue.start_next().unwrap();
        queue.finish_current(PlayOutcome::Finished, at(1)).unwrap();
        queue.enqueue(track(B, 100), None, at(2)).unwrap();
        assert!(!queue.go_back());
        assert_eq!(queue.history().count(), 1);
    }
}
