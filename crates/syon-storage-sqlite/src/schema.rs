//! Esquema de `syon.sqlite3`, la base única de música, recompensas y widgets (ADR-0048).

/// Versión del esquema, guardada en `PRAGMA user_version`. Una base de una versión posterior no se lee ni
/// se sobrescribe.
pub const DATABASE_SCHEMA_VERSION: i64 = 1;

/// Todas las tablas. Cada escritura lo ejecuta entero, así que una base ya escrita las tiene todas sin
/// importar qué almacén la creó.
pub(crate) const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS music_state (
    key TEXT PRIMARY KEY,
    value INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS music_queue (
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
CREATE TABLE IF NOT EXISTS music_history (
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
CREATE TABLE IF NOT EXISTS music_playlists (
    name_key TEXT PRIMARY KEY,
    name TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS music_playlist_tracks (
    name_key TEXT NOT NULL,
    position INTEGER NOT NULL,
    video_id TEXT NOT NULL,
    title TEXT NOT NULL,
    artist TEXT NOT NULL,
    duration_ms INTEGER NOT NULL,
    thumbnail TEXT,
    PRIMARY KEY (name_key, position)
);
CREATE TABLE IF NOT EXISTS music_search_cache (
    query_key TEXT PRIMARY KEY,
    saved_at_ms INTEGER NOT NULL,
    video_id TEXT NOT NULL,
    title TEXT NOT NULL,
    artist TEXT NOT NULL,
    duration_ms INTEGER NOT NULL,
    thumbnail TEXT
);
CREATE TABLE IF NOT EXISTS reward_mappings (
    position INTEGER PRIMARY KEY,
    platform TEXT NOT NULL,
    title TEXT NOT NULL,
    media TEXT NOT NULL,
    volume REAL NOT NULL,
    scale REAL NOT NULL,
    pos_kind TEXT NOT NULL,
    pos_x INTEGER,
    pos_y INTEGER,
    duration_ms INTEGER
);
CREATE TABLE IF NOT EXISTS widget_counters (
    name TEXT PRIMARY KEY,
    value INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS widget_chatters (
    utc_day INTEGER NOT NULL,
    position INTEGER NOT NULL,
    name TEXT NOT NULL,
    count INTEGER NOT NULL,
    color TEXT,
    roles INTEGER NOT NULL,
    PRIMARY KEY (utc_day, position)
);
CREATE INDEX IF NOT EXISTS music_history_finished_at ON music_history (finished_at_ms DESC);
"#;
