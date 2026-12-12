//! Migración de las bases anteriores a ADR-0048 (`music`, `rewards` y `widgets`) a `syon.sqlite3`.

use crate::{
    db::{self, DbError},
    schema::{DATABASE_SCHEMA_VERSION, SCHEMA},
};
use rusqlite::{Connection, TransactionBehavior, params};
use std::{
    error::Error,
    fmt, fs, io,
    path::{Path, PathBuf},
};

const TRACK: &str = "video_id, title, artist, duration_ms, thumbnail";

/// Base antigua que se puede migrar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyDatabase {
    /// `music.sqlite3`.
    Music,
    /// `rewards.sqlite3`.
    Rewards,
    /// `widgets.sqlite3`.
    Widgets,
}

/// Por qué una base antigua no se migró. No copia datos de la base.
#[derive(Debug)]
pub enum LegacyError {
    /// La base única ya tiene datos de ese dominio: no se mezclan ni se sobrescriben.
    AlreadyHasData,
    /// No se pudo leer, copiar o renombrar.
    Failed(String),
}

impl fmt::Display for LegacyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyHasData => f.write_str("la base única ya tiene datos de ese tipo"),
            Self::Failed(detail) => f.write_str(detail),
        }
    }
}

impl Error for LegacyError {}

impl From<DbError> for LegacyError {
    fn from(error: DbError) -> Self {
        Self::Failed(match error {
            DbError::Io(source) => source.to_string(),
            DbError::Invalid(detail) => detail,
        })
    }
}

impl From<rusqlite::Error> for LegacyError {
    fn from(error: rusqlite::Error) -> Self {
        DbError::from(error).into()
    }
}

impl LegacyDatabase {
    /// Tabla antigua, tabla nueva y columnas que se copian.
    fn tables(self) -> Vec<(&'static str, &'static str, String)> {
        let requested = format!("{TRACK}, platform, author_id, requester_name");
        match self {
            Self::Music => vec![
                ("music_state", "music_state", "key, value".into()),
                ("queue", "music_queue", format!("position, {requested}")),
                (
                    "history",
                    "music_history",
                    format!("id, finished_at_ms, outcome, {requested}"),
                ),
                ("playlists", "music_playlists", "name_key, name".into()),
                (
                    "playlist_tracks",
                    "music_playlist_tracks",
                    format!("name_key, position, {TRACK}"),
                ),
                (
                    "search_cache",
                    "music_search_cache",
                    format!("query_key, saved_at_ms, {TRACK}"),
                ),
            ],
            Self::Rewards => vec![(
                "rewards",
                "reward_mappings",
                "position, platform, title, media, volume, scale, pos_kind, pos_x, pos_y, \
                 duration_ms"
                    .into(),
            )],
            Self::Widgets => vec![
                ("counters", "widget_counters", "name, value".into()),
                (
                    "chatters",
                    "widget_chatters",
                    "utc_day, position, name, count, color, roles".into(),
                ),
            ],
        }
    }
}

/// Copia `legacy` dentro de `target` en una sola transacción y después la renombra a `*.bak`.
///
/// Devuelve `None` si `legacy` no existe. Si algo falla, `target` queda como estaba y `legacy` no se mueve,
/// así que se reintenta en el siguiente arranque.
pub fn migrate_legacy(
    target: &Path,
    legacy: &Path,
    kind: LegacyDatabase,
) -> Result<Option<PathBuf>, LegacyError> {
    if !legacy.try_exists().map_err(io_failure)? {
        return Ok(None);
    }
    let source = legacy
        .to_str()
        .ok_or_else(|| LegacyError::Failed("la ruta no es texto válido".to_owned()))?;
    let mut connection = db::open_read_write(target)?;
    connection.execute("ATTACH DATABASE ?1 AS legacy", params![source])?;
    copy(&mut connection, kind)?;
    connection.execute_batch("DETACH DATABASE legacy")?;
    let backup = free_backup(legacy);
    match fs::rename(legacy, &backup) {
        Ok(()) => Ok(Some(backup)),
        // Otro proceso de SYON la migró a la vez.
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(io_failure(error)),
    }
}

fn copy(connection: &mut Connection, kind: LegacyDatabase) -> Result<(), LegacyError> {
    let version: i64 =
        connection.pragma_query_value(Some("legacy"), "user_version", |row| row.get(0))?;
    if version > DATABASE_SCHEMA_VERSION {
        return Err(LegacyError::Failed(format!(
            "es de una versión más nueva de SYON (esquema {version})"
        )));
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    db::schema_version(&transaction, DATABASE_SCHEMA_VERSION)?;
    transaction.execute_batch(SCHEMA)?;
    for (old, new, columns) in kind.tables() {
        if !transaction.table_exists(Some("legacy"), old)? {
            continue;
        }
        let used: bool = transaction.query_row(
            &format!("SELECT EXISTS (SELECT 1 FROM main.{new})"),
            [],
            |row| row.get(0),
        )?;
        if used {
            return Err(LegacyError::AlreadyHasData);
        }
        transaction.execute(
            &format!("INSERT INTO main.{new} ({columns}) SELECT {columns} FROM legacy.{old}"),
            [],
        )?;
    }
    transaction.execute_batch(&format!("PRAGMA user_version = {DATABASE_SCHEMA_VERSION}"))?;
    transaction.commit()?;
    Ok(())
}

fn io_failure(error: io::Error) -> LegacyError {
    LegacyError::Failed(error.to_string())
}

/// `<archivo>.bak`, o `.bak.N` si ya hay uno: un respaldo anterior nunca se pisa.
fn free_backup(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".bak");
    let mut backup = PathBuf::from(&name);
    let mut n = 1;
    while backup.exists() {
        let mut numbered = name.clone();
        numbered.push(format!(".{n}"));
        backup = numbered.into();
        n += 1;
    }
    backup
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            static COUNTER: AtomicU32 = AtomicU32::new(0);
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("syon-legacy-{}-{n}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn database(path: &Path, sql: &str) {
        Connection::open(path).unwrap().execute_batch(sql).unwrap();
    }

    fn count(path: &Path, table: &str) -> i64 {
        Connection::open(path)
            .unwrap()
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    }

    const COUNTERS: &str = "CREATE TABLE counters (name TEXT PRIMARY KEY, value INTEGER NOT NULL);
        INSERT INTO counters VALUES ('deaths', 7); PRAGMA user_version = 1;";

    #[test]
    fn copies_each_database_and_keeps_a_backup() {
        let dir = TempDir::new();
        let target = dir.0.join("syon.sqlite3");
        let music = dir.0.join("music.sqlite3");
        let widgets = dir.0.join("widgets.sqlite3");
        database(
            &music,
            "CREATE TABLE history (id INTEGER PRIMARY KEY AUTOINCREMENT, finished_at_ms INTEGER, \
             outcome TEXT, video_id TEXT, title TEXT, artist TEXT, duration_ms INTEGER, \
             thumbnail TEXT, platform TEXT, author_id TEXT, requester_name TEXT);
             INSERT INTO history VALUES (5, 1, 'played', 'v', 't', 'a', 2, NULL, NULL, NULL, NULL);",
        );
        database(&widgets, COUNTERS);

        for (path, kind) in [
            (&music, LegacyDatabase::Music),
            (&widgets, LegacyDatabase::Widgets),
        ] {
            assert!(
                migrate_legacy(&target, path, kind)
                    .unwrap()
                    .unwrap()
                    .is_file()
            );
            assert!(!path.exists());
        }

        assert_eq!(count(&target, "music_history"), 1);
        assert_eq!(count(&target, "widget_counters"), 1);
    }

    #[test]
    fn a_missing_database_creates_nothing() {
        let dir = TempDir::new();
        let target = dir.0.join("syon.sqlite3");
        let result = migrate_legacy(&target, &dir.0.join("no.sqlite3"), LegacyDatabase::Music);
        assert!(result.unwrap().is_none());
        assert!(!target.exists());
    }

    #[test]
    fn existing_data_or_a_broken_database_leaves_the_old_file_in_place() {
        let dir = TempDir::new();
        let target = dir.0.join("syon.sqlite3");
        let widgets = dir.0.join("widgets.sqlite3");
        database(&widgets, COUNTERS);
        migrate_legacy(&target, &widgets, LegacyDatabase::Widgets).unwrap();
        database(&widgets, COUNTERS);
        let broken = dir.0.join("rewards.sqlite3");
        fs::write(&broken, "esto no es una base de datos, ni de lejos").unwrap();

        let again = migrate_legacy(&target, &widgets, LegacyDatabase::Widgets);
        assert!(matches!(again, Err(LegacyError::AlreadyHasData)));
        assert!(migrate_legacy(&target, &broken, LegacyDatabase::Rewards).is_err());

        assert!(widgets.is_file() && broken.is_file());
        assert_eq!(count(&target, "widget_counters"), 1);
    }
}
