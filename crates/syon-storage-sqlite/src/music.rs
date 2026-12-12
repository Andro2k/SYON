use crate::db::{self, DbError};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, TransactionBehavior, params};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use syon_app::{
    HistoryEntry, MAX_PLAYLIST_TRACKS, MusicState, MusicStore, MusicStoreError, PlayOutcome,
    Playlist, PlaylistSummary, QueueEntry, Requester, TopTrack, Track, VideoId,
};
use syon_domain::{Platform, Timestamp};

/// Versión del esquema de `music.sqlite3`, guardada en `PRAGMA user_version`. Una base de una versión
/// posterior no se lee ni se sobrescribe.
pub const MUSIC_SCHEMA_VERSION: i64 = 1;

/// Pistas que conserva el historial; al pasarse, se descartan las más antiguas.
const HISTORY_KEEP: i64 = 1_000;

/// Búsquedas que conserva la caché; al pasarse, se descartan las más antiguas.
const SEARCH_CACHE_KEEP: i64 = 500;

const CREATE_TABLES: &str = "CREATE TABLE IF NOT EXISTS music_state (
    key TEXT PRIMARY KEY,
    value INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS queue (
    position INTEGER PRIMARY KEY,
    video_id TEXT NOT NULL,
    title TEXT NOT NULL,
    artist TEXT NOT NULL,
    duration_ms INTEGER NOT NULL,
    thumbnail TEXT,
    platform TEXT,
    author_id TEXT,
    requester_name TEXT
);
CREATE TABLE IF NOT EXISTS history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    finished_at_ms INTEGER NOT NULL,
    outcome TEXT NOT NULL,
    video_id TEXT NOT NULL,
    title TEXT NOT NULL,
    artist TEXT NOT NULL,
    duration_ms INTEGER NOT NULL,
    thumbnail TEXT,
    platform TEXT,
    author_id TEXT,
    requester_name TEXT
);
CREATE TABLE IF NOT EXISTS playlists (
    name_key TEXT PRIMARY KEY,
    name TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS playlist_tracks (
    name_key TEXT NOT NULL,
    position INTEGER NOT NULL,
    video_id TEXT NOT NULL,
    title TEXT NOT NULL,
    artist TEXT NOT NULL,
    duration_ms INTEGER NOT NULL,
    thumbnail TEXT,
    PRIMARY KEY (name_key, position)
);
CREATE TABLE IF NOT EXISTS search_cache (
    query_key TEXT PRIMARY KEY,
    saved_at_ms INTEGER NOT NULL,
    video_id TEXT NOT NULL,
    title TEXT NOT NULL,
    artist TEXT NOT NULL,
    duration_ms INTEGER NOT NULL,
    thumbnail TEXT
)";

/// Guarda lo de la música (cola y volumen, historial, playlists y búsquedas resueltas) en un archivo
/// SQLite aparte de las recompensas y los widgets. Solo guarda datos de pistas, nunca audio. Como los
/// otros almacenes, abre el archivo en cada operación y no guarda ninguna conexión; cada escritura es
/// una transacción, así que si falla el estado anterior sigue.
///
/// Las duraciones se guardan en milisegundos: lo que sobre de un milisegundo se pierde.
#[derive(Debug, Clone)]
pub struct SqliteMusicStore {
    path: PathBuf,
}

impl SqliteMusicStore {
    /// Crea el adaptador para el archivo `path`. No toca el disco hasta la primera operación.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Ruta del archivo.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Lee con una conexión de solo lectura. Si el archivo no existe devuelve `empty`, sin crearlo.
    fn read<T>(
        &self,
        empty: T,
        query: impl FnOnce(&Connection) -> Result<T, DbError>,
    ) -> Result<T, DbError> {
        let Some(connection) = db::open_read_only(&self.path)? else {
            return Ok(empty);
        };
        db::schema_version(&connection, MUSIC_SCHEMA_VERSION)?;
        query(&connection)
    }

    /// Escribe dentro de una transacción: si algo falla, `Drop` la deshace y el estado anterior sigue.
    fn write<T>(
        &self,
        change: impl FnOnce(&Transaction<'_>) -> Result<T, DbError>,
    ) -> Result<T, DbError> {
        let mut connection = db::open_read_write(&self.path)?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        db::schema_version(&transaction, MUSIC_SCHEMA_VERSION)?;
        transaction.execute_batch(CREATE_TABLES)?;
        let value = change(&transaction)?;
        transaction.execute_batch(&format!("PRAGMA user_version = {MUSIC_SCHEMA_VERSION}"))?;
        transaction.commit()?;
        Ok(value)
    }
}

impl MusicStore for SqliteMusicStore {
    fn load_state(&self) -> Result<MusicState, MusicStoreError> {
        self.read(MusicState::default(), |connection| {
            let mut state = MusicState::default();
            if connection.table_exists(None, "music_state")? {
                let volume: Option<i64> = connection
                    .query_row(
                        "SELECT value FROM music_state WHERE key = 'volume'",
                        [],
                        |row| row.get(0),
                    )
                    .optional()?;
                state.volume = volume.map(volume_from_db).transpose()?;
            }
            if connection.table_exists(None, "queue")? {
                let mut statement = connection.prepare(
                    "SELECT video_id, title, artist, duration_ms, thumbnail, \
                     platform, author_id, requester_name FROM queue ORDER BY position",
                )?;
                let mut rows = statement.query([])?;
                while let Some(row) = rows.next()? {
                    state.queue.push(queue_entry_from_row(row, 0)?);
                }
            }
            Ok(state)
        })
        .map_err(store_error)
    }

    fn save_state(&self, state: &MusicState) -> Result<(), MusicStoreError> {
        self.write(|transaction| {
            transaction.execute("DELETE FROM music_state", [])?;
            if let Some(volume) = state.volume {
                transaction.execute(
                    "INSERT INTO music_state (key, value) VALUES ('volume', ?1)",
                    params![i64::from(volume)],
                )?;
            }
            transaction.execute("DELETE FROM queue", [])?;
            let mut insert = transaction.prepare(
                "INSERT INTO queue (position, video_id, title, artist, duration_ms, thumbnail, \
                 platform, author_id, requester_name) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )?;
            for (position, entry) in (0_i64..).zip(&state.queue) {
                let (platform, author_id, name) = requester_columns(entry.requester.as_ref());
                insert.execute(params![
                    position,
                    entry.track.id.as_str(),
                    entry.track.title,
                    entry.track.artist,
                    duration_to_db(entry.track.duration)?,
                    entry.track.thumbnail,
                    platform,
                    author_id,
                    name,
                ])?;
            }
            Ok(())
        })
        .map_err(store_error)
    }

    fn record_history(&self, entry: &HistoryEntry) -> Result<(), MusicStoreError> {
        self.write(|transaction| {
            let (platform, author_id, name) = requester_columns(entry.entry.requester.as_ref());
            let track = &entry.entry.track;
            transaction.execute(
                "INSERT INTO history (finished_at_ms, outcome, video_id, title, artist, \
                 duration_ms, thumbnail, platform, author_id, requester_name) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    entry.finished_at.as_unix_ms(),
                    outcome_text(entry.outcome),
                    track.id.as_str(),
                    track.title,
                    track.artist,
                    duration_to_db(track.duration)?,
                    track.thumbnail,
                    platform,
                    author_id,
                    name,
                ],
            )?;
            transaction.execute(
                "DELETE FROM history WHERE id NOT IN \
                 (SELECT id FROM history ORDER BY id DESC LIMIT ?1)",
                params![HISTORY_KEEP],
            )?;
            Ok(())
        })
        .map_err(store_error)
    }

    fn recent_history(&self, limit: usize) -> Result<Vec<HistoryEntry>, MusicStoreError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        self.read(Vec::new(), |connection| {
            if !connection.table_exists(None, "history")? {
                return Ok(Vec::new());
            }
            let mut statement = connection.prepare(
                "SELECT video_id, title, artist, duration_ms, thumbnail, platform, author_id, \
                 requester_name, finished_at_ms, outcome FROM history ORDER BY id DESC LIMIT ?1",
            )?;
            let mut rows = statement.query(params![limit])?;
            let mut history = Vec::new();
            while let Some(row) = rows.next()? {
                history.push(HistoryEntry {
                    entry: queue_entry_from_row(row, 0)?,
                    finished_at: Timestamp::from_unix_ms(row.get(8)?),
                    outcome: parse_outcome(&row.get::<_, String>(9)?)?,
                });
            }
            Ok(history)
        })
        .map_err(store_error)
    }

    fn top_tracks(&self, limit: usize) -> Result<Vec<TopTrack>, MusicStoreError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        self.read(Vec::new(), |connection| {
            if !connection.table_exists(None, "history")? {
                return Ok(Vec::new());
            }
            // MAX(id) en la lista hace que SQLite tome el resto de columnas de la última vez que sonó la pista.
            let mut statement = connection.prepare(
                "SELECT video_id, title, artist, duration_ms, thumbnail, COUNT(*) AS plays, MAX(id) AS last \
                 FROM history WHERE outcome <> 'failed' GROUP BY video_id \
                 ORDER BY plays DESC, last DESC LIMIT ?1",
            )?;
            let mut rows = statement.query(params![limit])?;
            let mut top = Vec::new();
            while let Some(row) = rows.next()? {
                let plays: i64 = row.get(5)?;
                top.push(TopTrack {
                    track: track_from_row(row, 0)?,
                    plays: u32::try_from(plays).unwrap_or(u32::MAX),
                });
            }
            Ok(top)
        })
        .map_err(store_error)
    }

    fn list_playlists(&self) -> Result<Vec<PlaylistSummary>, MusicStoreError> {
        self.read(Vec::new(), |connection| {
            if !connection.table_exists(None, "playlists")?
                || !connection.table_exists(None, "playlist_tracks")?
            {
                return Ok(Vec::new());
            }
            let mut statement = connection.prepare(
                "SELECT p.name, COUNT(t.position) FROM playlists p \
                 LEFT JOIN playlist_tracks t ON t.name_key = p.name_key \
                 GROUP BY p.name_key ORDER BY p.name_key",
            )?;
            let mut rows = statement.query([])?;
            let mut playlists = Vec::new();
            while let Some(row) = rows.next()? {
                let tracks: i64 = row.get(1)?;
                playlists.push(PlaylistSummary {
                    name: row.get(0)?,
                    tracks: usize::try_from(tracks).map_err(|_| {
                        DbError::Invalid("la base de datos cuenta pistas negativas".to_owned())
                    })?,
                });
            }
            Ok(playlists)
        })
        .map_err(store_error)
    }

    fn load_playlist(&self, name: &str) -> Result<Option<Playlist>, MusicStoreError> {
        let key = name_key(name);
        self.read(None, |connection| {
            if !connection.table_exists(None, "playlists")?
                || !connection.table_exists(None, "playlist_tracks")?
            {
                return Ok(None);
            }
            let stored: Option<String> = connection
                .query_row(
                    "SELECT name FROM playlists WHERE name_key = ?1",
                    params![key],
                    |row| row.get(0),
                )
                .optional()?;
            let Some(stored) = stored else {
                return Ok(None);
            };
            let mut playlist = Playlist::new(&stored).map_err(|_| {
                DbError::Invalid("la base de datos trae un nombre de playlist no válido".to_owned())
            })?;
            let mut statement = connection.prepare(
                "SELECT video_id, title, artist, duration_ms, thumbnail FROM playlist_tracks \
                 WHERE name_key = ?1 ORDER BY position",
            )?;
            let mut rows = statement.query(params![key])?;
            while let Some(row) = rows.next()? {
                playlist.tracks.push(track_from_row(row, 0)?);
            }
            Ok(Some(playlist))
        })
        .map_err(store_error)
    }

    fn save_playlist(&self, playlist: &Playlist) -> Result<(), MusicStoreError> {
        if playlist.tracks.len() > MAX_PLAYLIST_TRACKS {
            return Err(MusicStoreError::Store(format!(
                "una playlist no puede tener más de {MAX_PLAYLIST_TRACKS} pistas"
            )));
        }
        let key = name_key(playlist.name());
        self.write(|transaction| {
            transaction.execute(
                "INSERT INTO playlists (name_key, name) VALUES (?1, ?2) \
                 ON CONFLICT (name_key) DO UPDATE SET name = excluded.name",
                params![key, playlist.name()],
            )?;
            transaction.execute(
                "DELETE FROM playlist_tracks WHERE name_key = ?1",
                params![key],
            )?;
            let mut insert = transaction.prepare(
                "INSERT INTO playlist_tracks (name_key, position, video_id, title, artist, \
                 duration_ms, thumbnail) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;
            for (position, track) in (0_i64..).zip(&playlist.tracks) {
                insert.execute(params![
                    key,
                    position,
                    track.id.as_str(),
                    track.title,
                    track.artist,
                    duration_to_db(track.duration)?,
                    track.thumbnail,
                ])?;
            }
            Ok(())
        })
        .map_err(store_error)
    }

    fn delete_playlist(&self, name: &str) -> Result<bool, MusicStoreError> {
        let key = name_key(name);
        self.write(|transaction| {
            transaction.execute(
                "DELETE FROM playlist_tracks WHERE name_key = ?1",
                params![key],
            )?;
            let deleted =
                transaction.execute("DELETE FROM playlists WHERE name_key = ?1", params![key])?;
            Ok(deleted > 0)
        })
        .map_err(store_error)
    }

    fn cached_search(
        &self,
        query: &str,
        newer_than: Timestamp,
    ) -> Result<Option<Track>, MusicStoreError> {
        let key = name_key(query);
        self.read(None, |connection| {
            if !connection.table_exists(None, "search_cache")? {
                return Ok(None);
            }
            let mut statement = connection.prepare(
                "SELECT video_id, title, artist, duration_ms, thumbnail FROM search_cache \
                 WHERE query_key = ?1 AND saved_at_ms >= ?2",
            )?;
            let mut rows = statement.query(params![key, newer_than.as_unix_ms()])?;
            rows.next()?.map(|row| track_from_row(row, 0)).transpose()
        })
        .map_err(store_error)
    }

    fn cache_search(
        &self,
        query: &str,
        track: &Track,
        now: Timestamp,
    ) -> Result<(), MusicStoreError> {
        let key = name_key(query);
        self.write(|transaction| {
            transaction.execute(
                "INSERT OR REPLACE INTO search_cache \
                 (query_key, saved_at_ms, video_id, title, artist, duration_ms, thumbnail) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    key,
                    now.as_unix_ms(),
                    track.id.as_str(),
                    track.title,
                    track.artist,
                    duration_to_db(track.duration)?,
                    track.thumbnail,
                ],
            )?;
            transaction.execute(
                "DELETE FROM search_cache WHERE query_key NOT IN \
                 (SELECT query_key FROM search_cache ORDER BY saved_at_ms DESC, query_key LIMIT ?1)",
                params![SEARCH_CACHE_KEEP],
            )?;
            Ok(())
        })
        .map_err(store_error)
    }
}

/// Traduce el fallo de bajo nivel al error del puerto, sin la ruta del archivo.
fn store_error(error: DbError) -> MusicStoreError {
    MusicStoreError::Store(match error {
        DbError::Io(source) => format!("error de acceso a la base de datos: {source}"),
        DbError::Invalid(detail) => detail,
    })
}

/// Clave con la que se compara un nombre o una búsqueda: sin espacios en los extremos y sin
/// distinguir mayúsculas.
fn name_key(text: &str) -> String {
    text.trim().to_lowercase()
}

fn duration_to_db(duration: Duration) -> Result<i64, DbError> {
    i64::try_from(duration.as_millis())
        .map_err(|_| DbError::Invalid("una duración es demasiado grande para guardarse".to_owned()))
}

fn volume_from_db(value: i64) -> Result<u8, DbError> {
    u8::try_from(value)
        .ok()
        .filter(|volume| *volume <= 100)
        .ok_or_else(|| {
            DbError::Invalid("la base de datos trae un volumen fuera de rango".to_owned())
        })
}

/// Columnas de quien pidió una pista; las tres son `NULL` en una pista del streamer.
fn requester_columns(
    requester: Option<&Requester>,
) -> (Option<&'static str>, Option<&str>, Option<&str>) {
    match requester {
        Some(requester) => (
            Some(platform_text(requester.platform)),
            requester.author_id.as_deref(),
            Some(requester.name.as_str()),
        ),
        None => (None, None, None),
    }
}

fn platform_text(platform: Platform) -> &'static str {
    match platform {
        Platform::Kick => "kick",
        Platform::Twitch => "twitch",
    }
}

fn parse_platform(text: &str) -> Result<Platform, DbError> {
    match text {
        "kick" => Ok(Platform::Kick),
        "twitch" => Ok(Platform::Twitch),
        _ => Err(DbError::Invalid(
            "la base de datos trae una plataforma desconocida".to_owned(),
        )),
    }
}

fn outcome_text(outcome: PlayOutcome) -> &'static str {
    match outcome {
        PlayOutcome::Finished => "finished",
        PlayOutcome::Skipped => "skipped",
        PlayOutcome::Failed => "failed",
    }
}

fn parse_outcome(text: &str) -> Result<PlayOutcome, DbError> {
    match text {
        "finished" => Ok(PlayOutcome::Finished),
        "skipped" => Ok(PlayOutcome::Skipped),
        "failed" => Ok(PlayOutcome::Failed),
        _ => Err(DbError::Invalid(
            "la base de datos trae un resultado de pista desconocido".to_owned(),
        )),
    }
}

/// Lee una pista de cinco columnas seguidas desde `at`: identificador, título, artista, duración y
/// miniatura.
fn track_from_row(row: &Row<'_>, at: usize) -> Result<Track, DbError> {
    let id: String = row.get(at)?;
    let id = VideoId::parse(&id).ok_or_else(|| {
        DbError::Invalid("la base de datos trae un identificador de vídeo no válido".to_owned())
    })?;
    let duration_ms: i64 = row.get(at + 3)?;
    let duration = u64::try_from(duration_ms)
        .map(Duration::from_millis)
        .map_err(|_| DbError::Invalid("la base de datos trae una duración negativa".to_owned()))?;
    Ok(Track {
        id,
        title: row.get(at + 1)?,
        artist: row.get(at + 2)?,
        duration,
        thumbnail: row.get(at + 4)?,
    })
}

/// Lee una pista y quien la pidió: ocho columnas seguidas desde `at`.
fn queue_entry_from_row(row: &Row<'_>, at: usize) -> Result<QueueEntry, DbError> {
    let track = track_from_row(row, at)?;
    let platform: Option<String> = row.get(at + 5)?;
    let requester = match platform {
        None => None,
        Some(platform) => {
            let name: Option<String> = row.get(at + 7)?;
            Some(Requester {
                platform: parse_platform(&platform)?,
                author_id: row.get(at + 6)?,
                name: name.ok_or_else(|| {
                    DbError::Invalid("la base de datos trae a quien pide sin nombre".to_owned())
                })?,
            })
        }
    };
    Ok(QueueEntry { track, requester })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        sync::atomic::{AtomicU32, Ordering},
    };

    /// Carpeta temporal única que se borra al soltarla (sin dependencias de prueba).
    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            static COUNTER: AtomicU32 = AtomicU32::new(0);
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("syon-music-{}-{n}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn file(&self) -> PathBuf {
            self.0.join("music.sqlite3")
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const A: &str = "AAAAAAAAAAA";
    const B: &str = "BBBBBBBBBBB";
    const C: &str = "CCCCCCCCCCC";

    fn track(id: &str, seconds: u64) -> Track {
        Track {
            id: VideoId::parse(id).unwrap(),
            title: format!("título {id}"),
            artist: "artista ñandú".into(),
            duration: Duration::from_secs(seconds),
            thumbnail: Some(format!("https://i.ytimg.com/vi/{id}/hq.jpg")),
        }
    }

    fn entry(id: &str, requester: Option<Requester>) -> QueueEntry {
        QueueEntry {
            track: track(id, 200),
            requester,
        }
    }

    fn ana() -> Requester {
        Requester {
            platform: Platform::Twitch,
            author_id: Some("42".into()),
            name: "Ana".into(),
        }
    }

    fn at(ms: i64) -> Timestamp {
        Timestamp::from_unix_ms(ms)
    }

    fn store(dir: &TempDir) -> SqliteMusicStore {
        SqliteMusicStore::new(dir.file())
    }

    fn history(id: &str, finished: i64) -> HistoryEntry {
        HistoryEntry {
            entry: entry(id, Some(ana())),
            outcome: PlayOutcome::Finished,
            finished_at: at(finished),
        }
    }

    // --- cola y volumen ---

    #[test]
    fn sin_archivo_todo_esta_vacio_y_no_se_crea() {
        let dir = TempDir::new();
        let store = store(&dir);
        assert_eq!(store.load_state().unwrap(), MusicState::default());
        assert!(store.recent_history(10).unwrap().is_empty());
        assert!(store.list_playlists().unwrap().is_empty());
        assert_eq!(store.load_playlist("x").unwrap(), None);
        assert_eq!(store.cached_search("x", at(0)).unwrap(), None);
        assert!(!dir.file().exists());
    }

    #[test]
    fn el_estado_guarda_volumen_y_cola_con_o_sin_quien_pidio() {
        let dir = TempDir::new();
        let store = store(&dir);
        let sin_id = Requester {
            platform: Platform::Kick,
            author_id: None,
            name: "Luis".into(),
        };
        let state = MusicState {
            volume: Some(35),
            queue: vec![
                entry(A, Some(ana())),
                entry(B, None),
                entry(C, Some(sin_id)),
            ],
        };
        store.save_state(&state).unwrap();
        assert_eq!(store.load_state().unwrap(), state);
    }

    #[test]
    fn guardar_el_estado_sustituye_al_anterior() {
        let dir = TempDir::new();
        let store = store(&dir);
        store
            .save_state(&MusicState {
                volume: Some(10),
                queue: vec![entry(A, None), entry(B, None)],
            })
            .unwrap();
        let nuevo = MusicState {
            volume: None,
            queue: vec![entry(C, None)],
        };
        store.save_state(&nuevo).unwrap();
        assert_eq!(store.load_state().unwrap(), nuevo);
        store.save_state(&MusicState::default()).unwrap();
        assert_eq!(store.load_state().unwrap(), MusicState::default());
    }

    #[test]
    fn la_cola_conserva_el_orden_y_el_texto_que_no_es_ascii() {
        let dir = TempDir::new();
        let store = store(&dir);
        let mut raro = entry(A, None);
        raro.track.title = "canción 日本語 \"comillas\" 'simples'; DROP TABLE queue;--".into();
        let state = MusicState {
            volume: Some(0),
            queue: vec![entry(C, None), raro, entry(B, None)],
        };
        store.save_state(&state).unwrap();
        let cargado = store.load_state().unwrap();
        assert_eq!(cargado, state);
        assert_eq!(cargado.queue[1].track.id.as_str(), A);
    }

    #[test]
    fn una_pista_sin_miniatura_vuelve_sin_miniatura() {
        let dir = TempDir::new();
        let store = store(&dir);
        let mut sin = entry(A, None);
        sin.track.thumbnail = None;
        let state = MusicState {
            volume: None,
            queue: vec![sin],
        };
        store.save_state(&state).unwrap();
        assert_eq!(store.load_state().unwrap(), state);
    }

    // --- historial ---

    #[test]
    fn el_historial_devuelve_lo_mas_nuevo_primero_y_respeta_el_limite() {
        let dir = TempDir::new();
        let store = store(&dir);
        for (id, ms, outcome) in [
            (A, 1_000, PlayOutcome::Finished),
            (B, 2_000, PlayOutcome::Skipped),
            (C, 3_000, PlayOutcome::Failed),
        ] {
            let mut item = history(id, ms);
            item.outcome = outcome;
            store.record_history(&item).unwrap();
        }
        let ultimas = store.recent_history(2).unwrap();
        assert_eq!(ultimas.len(), 2);
        assert_eq!(ultimas[0].entry.track.id.as_str(), C);
        assert_eq!(ultimas[0].outcome, PlayOutcome::Failed);
        assert_eq!(ultimas[0].finished_at, at(3_000));
        assert_eq!(ultimas[1].entry.track.id.as_str(), B);
        assert_eq!(ultimas[1].outcome, PlayOutcome::Skipped);
        assert_eq!(ultimas[1].entry.requester, Some(ana()));
        assert!(store.recent_history(0).unwrap().is_empty());
        assert_eq!(store.recent_history(100).unwrap().len(), 3);
    }

    #[test]
    fn el_ranking_cuenta_lo_que_sono_y_deja_fuera_lo_que_fallo() {
        let dir = TempDir::new();
        let store = store(&dir);
        assert!(store.top_tracks(5).unwrap().is_empty());
        for (id, ms, outcome) in [
            (A, 1_000, PlayOutcome::Finished),
            (B, 2_000, PlayOutcome::Finished),
            (A, 3_000, PlayOutcome::Skipped),
            (C, 4_000, PlayOutcome::Failed),
            (C, 5_000, PlayOutcome::Failed),
            (C, 6_000, PlayOutcome::Failed),
            (B, 7_000, PlayOutcome::Finished),
        ] {
            let mut item = history(id, ms);
            item.outcome = outcome;
            store.record_history(&item).unwrap();
        }

        let top = store.top_tracks(10).unwrap();

        // A y B suenan dos veces; B sonó después, así que va primero. C solo falló.
        assert_eq!(
            top.iter()
                .map(|item| (item.track.id.as_str().to_owned(), item.plays))
                .collect::<Vec<_>>(),
            [(B.to_owned(), 2), (A.to_owned(), 2)]
        );
        assert_eq!(store.top_tracks(1).unwrap().len(), 1);
        assert!(store.top_tracks(0).unwrap().is_empty());
        assert_eq!(top[0].track.thumbnail, track(B, 200).thumbnail);
    }

    #[test]
    fn el_historial_descarta_lo_mas_antiguo_al_pasarse_del_tope() {
        let dir = TempDir::new();
        let store = store(&dir);
        let total = HISTORY_KEEP + 5;
        for index in 0..total {
            store.record_history(&history(A, index)).unwrap();
        }
        let todo = store.recent_history(usize::MAX).unwrap();
        assert_eq!(i64::try_from(todo.len()).unwrap(), HISTORY_KEEP);
        assert_eq!(todo[0].finished_at, at(total - 1));
        assert_eq!(todo.last().unwrap().finished_at, at(total - HISTORY_KEEP));
    }

    // --- playlists ---

    fn playlist(name: &str, ids: &[&str]) -> Playlist {
        let mut playlist = Playlist::new(name).unwrap();
        playlist.tracks = ids.iter().map(|id| track(id, 180)).collect();
        playlist
    }

    #[test]
    fn una_playlist_se_guarda_y_se_lee_con_sus_pistas_en_orden() {
        let dir = TempDir::new();
        let store = store(&dir);
        let rock = playlist("Rock Clásico", &[C, A, B]);
        store.save_playlist(&rock).unwrap();
        assert_eq!(store.load_playlist("Rock Clásico").unwrap(), Some(rock));
    }

    #[test]
    fn el_nombre_de_una_playlist_no_distingue_mayusculas_y_conserva_como_se_escribio() {
        let dir = TempDir::new();
        let store = store(&dir);
        store.save_playlist(&playlist("Rock", &[A])).unwrap();
        let leida = store.load_playlist("  rOCK ").unwrap().unwrap();
        assert_eq!(leida.name(), "Rock");
        // Guardar con otras mayúsculas sustituye la misma playlist y cambia cómo se muestra.
        store.save_playlist(&playlist("ROCK", &[B, C])).unwrap();
        let playlists = store.list_playlists().unwrap();
        assert_eq!(
            playlists,
            [PlaylistSummary {
                name: "ROCK".into(),
                tracks: 2
            }]
        );
        assert_eq!(
            store.load_playlist("rock").unwrap().unwrap().tracks.len(),
            2
        );
    }

    #[test]
    fn guardar_una_playlist_sustituye_sus_pistas() {
        let dir = TempDir::new();
        let store = store(&dir);
        store.save_playlist(&playlist("a", &[A, B, C])).unwrap();
        store.save_playlist(&playlist("a", &[B])).unwrap();
        let leida = store.load_playlist("a").unwrap().unwrap();
        assert_eq!(leida.tracks, vec![track(B, 180)]);
        store.save_playlist(&playlist("a", &[])).unwrap();
        assert!(store.load_playlist("a").unwrap().unwrap().tracks.is_empty());
    }

    #[test]
    fn el_listado_va_por_nombre_con_el_numero_de_pistas_y_cuenta_las_vacias() {
        let dir = TempDir::new();
        let store = store(&dir);
        store.save_playlist(&playlist("zeta", &[A])).unwrap();
        store.save_playlist(&playlist("alfa", &[A, B])).unwrap();
        store.save_playlist(&playlist("media", &[])).unwrap();
        let nombres: Vec<_> = store
            .list_playlists()
            .unwrap()
            .into_iter()
            .map(|p| (p.name, p.tracks))
            .collect();
        assert_eq!(
            nombres,
            [("alfa".into(), 2), ("media".into(), 0), ("zeta".into(), 1)]
        );
    }

    #[test]
    fn borrar_una_playlist_dice_si_existia_y_no_toca_las_demas() {
        let dir = TempDir::new();
        let store = store(&dir);
        store.save_playlist(&playlist("a", &[A, B])).unwrap();
        store.save_playlist(&playlist("b", &[C])).unwrap();
        assert!(store.delete_playlist("A").unwrap());
        assert_eq!(store.load_playlist("a").unwrap(), None);
        assert!(!store.delete_playlist("a").unwrap());
        assert_eq!(store.load_playlist("b").unwrap().unwrap().tracks.len(), 1);
        // Sus pistas tampoco quedan sueltas: una nueva con el mismo nombre empieza vacía.
        store.save_playlist(&playlist("a", &[])).unwrap();
        assert!(store.load_playlist("a").unwrap().unwrap().tracks.is_empty());
    }

    #[test]
    fn una_playlist_con_demasiadas_pistas_se_rechaza_sin_tocar_la_anterior() {
        let dir = TempDir::new();
        let store = store(&dir);
        store.save_playlist(&playlist("a", &[A])).unwrap();
        let mut enorme = playlist("a", &[]);
        enorme.tracks = (0..=MAX_PLAYLIST_TRACKS).map(|_| track(B, 100)).collect();
        assert!(matches!(
            store.save_playlist(&enorme),
            Err(MusicStoreError::Store(_))
        ));
        assert_eq!(store.load_playlist("a").unwrap().unwrap().tracks.len(), 1);
        enorme.tracks.pop();
        store.save_playlist(&enorme).unwrap();
        assert_eq!(
            store.load_playlist("a").unwrap().unwrap().tracks.len(),
            MAX_PLAYLIST_TRACKS
        );
    }

    // --- búsquedas guardadas ---

    #[test]
    fn una_busqueda_guardada_se_encuentra_sin_distinguir_mayusculas() {
        let dir = TempDir::new();
        let store = store(&dir);
        store
            .cache_search("Daft Punk", &track(A, 200), at(1_000))
            .unwrap();
        assert_eq!(
            store.cached_search("  daft punk ", at(0)).unwrap(),
            Some(track(A, 200))
        );
        assert_eq!(store.cached_search("otra cosa", at(0)).unwrap(), None);
    }

    #[test]
    fn una_busqueda_mas_vieja_que_el_limite_no_se_devuelve() {
        let dir = TempDir::new();
        let store = store(&dir);
        store.cache_search("x", &track(A, 200), at(1_000)).unwrap();
        assert!(store.cached_search("x", at(1_000)).unwrap().is_some());
        assert_eq!(store.cached_search("x", at(1_001)).unwrap(), None);
    }

    #[test]
    fn repetir_una_busqueda_sustituye_la_pista() {
        let dir = TempDir::new();
        let store = store(&dir);
        store.cache_search("x", &track(A, 200), at(1)).unwrap();
        store.cache_search("x", &track(B, 100), at(2)).unwrap();
        assert_eq!(
            store.cached_search("x", at(0)).unwrap(),
            Some(track(B, 100))
        );
    }

    #[test]
    fn la_cache_de_busquedas_descarta_las_mas_antiguas_al_pasarse_del_tope() {
        let dir = TempDir::new();
        let store = store(&dir);
        let total = SEARCH_CACHE_KEEP + 3;
        for index in 0..total {
            store
                .cache_search(&format!("busqueda {index}"), &track(A, 100), at(index))
                .unwrap();
        }
        assert_eq!(store.cached_search("busqueda 0", at(0)).unwrap(), None);
        assert_eq!(store.cached_search("busqueda 2", at(0)).unwrap(), None);
        assert!(store.cached_search("busqueda 3", at(0)).unwrap().is_some());
        let ultima = format!("busqueda {}", total - 1);
        assert!(store.cached_search(&ultima, at(0)).unwrap().is_some());
    }

    // --- archivo dañado o de otra versión ---

    #[test]
    fn una_base_de_una_version_posterior_no_se_lee_ni_se_sobrescribe() {
        let dir = TempDir::new();
        let store = store(&dir);
        store.save_state(&MusicState::default()).unwrap();
        Connection::open(dir.file())
            .unwrap()
            .execute_batch("PRAGMA user_version = 99")
            .unwrap();
        for error in [
            store.load_state().unwrap_err(),
            store.save_state(&MusicState::default()).unwrap_err(),
            store.save_playlist(&playlist("a", &[])).unwrap_err(),
        ] {
            let MusicStoreError::Store(detail) = error;
            assert!(detail.contains("versión más nueva"), "{detail}");
        }
    }

    #[test]
    fn un_archivo_que_no_es_sqlite_se_rechaza_y_no_se_toca() {
        let dir = TempDir::new();
        let contenido = b"esto no es una base de datos, es un texto largo para que SQLite no lo acepte como vacio".repeat(8);
        fs::write(dir.file(), &contenido).unwrap();
        let store = store(&dir);
        assert!(store.load_state().is_err());
        assert!(store.save_state(&MusicState::default()).is_err());
        assert_eq!(fs::read(dir.file()).unwrap(), contenido);
    }

    #[test]
    fn un_identificador_de_video_corrupto_se_rechaza_sin_copiar_el_dato() {
        let dir = TempDir::new();
        let store = store(&dir);
        store
            .save_state(&MusicState {
                volume: None,
                queue: vec![entry(A, None)],
            })
            .unwrap();
        Connection::open(dir.file())
            .unwrap()
            .execute("UPDATE queue SET video_id = 'secreto/privado'", [])
            .unwrap();
        let MusicStoreError::Store(detail) = store.load_state().unwrap_err();
        assert!(detail.contains("identificador de vídeo"), "{detail}");
        assert!(!detail.contains("secreto"), "{detail}");
    }

    #[test]
    fn un_volumen_fuera_de_rango_en_la_base_se_rechaza() {
        let dir = TempDir::new();
        let store = store(&dir);
        store
            .save_state(&MusicState {
                volume: Some(50),
                queue: vec![],
            })
            .unwrap();
        Connection::open(dir.file())
            .unwrap()
            .execute("UPDATE music_state SET value = 150", [])
            .unwrap();
        assert!(store.load_state().is_err());
    }

    #[test]
    fn una_plataforma_o_un_resultado_desconocidos_se_rechazan() {
        let dir = TempDir::new();
        let store = store(&dir);
        store
            .save_state(&MusicState {
                volume: None,
                queue: vec![entry(A, Some(ana()))],
            })
            .unwrap();
        store.record_history(&history(A, 1)).unwrap();
        let connection = Connection::open(dir.file()).unwrap();
        connection
            .execute("UPDATE queue SET platform = 'youtube'", [])
            .unwrap();
        connection
            .execute("UPDATE history SET outcome = 'explotó'", [])
            .unwrap();
        assert!(store.load_state().is_err());
        assert!(store.recent_history(1).is_err());
    }

    #[test]
    fn los_datos_se_conservan_entre_instancias_del_adaptador() {
        let dir = TempDir::new();
        store(&dir)
            .save_state(&MusicState {
                volume: Some(77),
                queue: vec![entry(A, Some(ana()))],
            })
            .unwrap();
        store(&dir).save_playlist(&playlist("a", &[B])).unwrap();
        let otra = store(&dir);
        assert_eq!(otra.load_state().unwrap().volume, Some(77));
        assert_eq!(otra.load_playlist("a").unwrap().unwrap().tracks.len(), 1);
    }
}
