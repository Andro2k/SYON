use crate::db::{self, DbError};
use rusqlite::{Connection, TransactionBehavior, params};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};
use syon_app::{
    ChatterCount, ChatterDay, Score, WidgetPersistentState, WidgetStateError, WidgetStateStore,
};
use syon_domain::ChatRoles;

/// Versión del esquema de `widgets.sqlite3`, guardada en `PRAGMA user_version`. Una base de una versión
/// posterior no se lee ni se sobrescribe.
pub const WIDGETS_SCHEMA_VERSION: i64 = 1;

const CREATE_TABLES: &str = "CREATE TABLE IF NOT EXISTS counters (
    name TEXT PRIMARY KEY,
    value INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS chatters (
    utc_day INTEGER NOT NULL,
    position INTEGER NOT NULL,
    name TEXT NOT NULL,
    count INTEGER NOT NULL,
    color TEXT,
    roles INTEGER NOT NULL,
    PRIMARY KEY (utc_day, position)
)";

const BROADCASTER: i64 = 1;
const MODERATOR: i64 = 2;
const VIP: i64 = 4;
const SUBSCRIBER: i64 = 8;

/// Guarda el estado duradero de los widgets (muertes, marcador y chatters por día UTC) en un archivo
/// SQLite aparte de las recompensas. Como [`SqliteRewardStore`](crate::SqliteRewardStore), abre el archivo
/// en cada operación y no guarda ninguna conexión.
///
/// Cada guardado reemplaza el estado completo dentro de una transacción y conserva solo los
/// `retained_days` días UTC más recientes. Un fallo se devuelve como [`WidgetStateError`]; no hay copia
/// en memoria que haga pasar por guardado lo que no lo está.
#[derive(Debug, Clone)]
pub struct SqliteWidgetStateStore {
    path: PathBuf,
    retained_days: usize,
}

impl SqliteWidgetStateStore {
    /// Crea el adaptador para el archivo `path`. No toca el disco hasta `load` o `save`. Se conserva al
    /// menos un día aunque se pida cero.
    pub fn new(path: impl Into<PathBuf>, retained_days: u8) -> Self {
        Self {
            path: path.into(),
            retained_days: usize::from(retained_days.max(1)),
        }
    }

    /// Ruta del archivo.
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn read(&self) -> Result<WidgetPersistentState, DbError> {
        let Some(connection) = db::open_read_only(&self.path)? else {
            return Ok(WidgetPersistentState::default());
        };
        db::schema_version(&connection, WIDGETS_SCHEMA_VERSION)?;
        let mut state = WidgetPersistentState::default();
        if connection.table_exists(None, "counters")? {
            read_counters(&connection, &mut state)?;
        }
        if connection.table_exists(None, "chatters")? {
            state.chatter_days = read_chatters(&connection)?;
        }
        Ok(state)
    }

    fn write(&self, state: &WidgetPersistentState) -> Result<(), DbError> {
        let kept = self.kept_days(state)?;
        let mut connection = db::open_read_write(&self.path)?;
        // Todo en una transacción: si algo falla, `Drop` la deshace y el estado anterior sigue.
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        db::schema_version(&transaction, WIDGETS_SCHEMA_VERSION)?;
        transaction.execute_batch(CREATE_TABLES)?;
        transaction.execute("DELETE FROM counters", [])?;
        transaction.execute("DELETE FROM chatters", [])?;
        for (name, value) in [
            ("deaths", state.deaths),
            ("wins", state.score.wins),
            ("losses", state.score.losses),
        ] {
            transaction.execute(
                "INSERT INTO counters (name, value) VALUES (?1, ?2)",
                params![name, to_i64(value)?],
            )?;
        }
        {
            let mut insert = transaction.prepare(
                "INSERT INTO chatters (utc_day, position, name, count, color, roles) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for day in state
                .chatter_days
                .iter()
                .filter(|d| kept.contains(&d.utc_day))
            {
                for (position, entry) in (0_i64..).zip(&day.entries) {
                    insert.execute(params![
                        day.utc_day,
                        position,
                        entry.name,
                        to_i64(entry.count)?,
                        entry.color,
                        roles_bits(entry.roles),
                    ])?;
                }
            }
        }
        transaction.execute_batch(&format!("PRAGMA user_version = {WIDGETS_SCHEMA_VERSION}"))?;
        transaction.commit()?;
        Ok(())
    }

    /// Los días UTC que se conservan: los `retained_days` más recientes. Un día repetido es un error de
    /// quien guarda, no algo que se fusione en silencio.
    fn kept_days(&self, state: &WidgetPersistentState) -> Result<BTreeSet<i64>, DbError> {
        let mut days = BTreeSet::new();
        for day in &state.chatter_days {
            if !days.insert(day.utc_day) {
                return Err(DbError::Invalid(
                    "el estado trae el mismo día UTC más de una vez".to_owned(),
                ));
            }
        }
        let excess = days.len().saturating_sub(self.retained_days);
        Ok(days.into_iter().skip(excess).collect())
    }
}

impl WidgetStateStore for SqliteWidgetStateStore {
    fn load(&self) -> Result<WidgetPersistentState, WidgetStateError> {
        self.read().map_err(store_error)
    }

    fn save(&self, state: &WidgetPersistentState) -> Result<(), WidgetStateError> {
        self.write(state).map_err(store_error)
    }
}

/// Traduce el fallo de bajo nivel al error del puerto, sin la ruta del archivo.
fn store_error(error: DbError) -> WidgetStateError {
    WidgetStateError::Store(match error {
        DbError::Io(source) => format!("error de acceso a la base de datos: {source}"),
        DbError::Invalid(detail) => detail,
    })
}

fn to_i64(value: u64) -> Result<i64, DbError> {
    i64::try_from(value)
        .map_err(|_| DbError::Invalid("un contador es demasiado grande para guardarse".to_owned()))
}

fn from_i64(value: i64) -> Result<u64, DbError> {
    u64::try_from(value)
        .map_err(|_| DbError::Invalid("la base de datos trae un contador negativo".to_owned()))
}

fn read_counters(
    connection: &Connection,
    state: &mut WidgetPersistentState,
) -> Result<(), DbError> {
    let mut statement = connection.prepare("SELECT name, value FROM counters")?;
    let mut rows = statement.query([])?;
    let mut score = Score::default();
    while let Some(row) = rows.next()? {
        let name: String = row.get(0)?;
        let value = from_i64(row.get(1)?)?;
        match name.as_str() {
            "deaths" => state.deaths = value,
            "wins" => score.wins = value,
            "losses" => score.losses = value,
            // Un contador desconocido es de una versión posterior que añadió datos: no se toca.
            _ => {}
        }
    }
    state.score = score;
    Ok(())
}

fn read_chatters(connection: &Connection) -> Result<Vec<ChatterDay>, DbError> {
    let mut statement = connection.prepare(
        "SELECT utc_day, name, count, color, roles FROM chatters ORDER BY utc_day, position",
    )?;
    let mut rows = statement.query([])?;
    let mut days: Vec<ChatterDay> = Vec::new();
    while let Some(row) = rows.next()? {
        let utc_day: i64 = row.get(0)?;
        let entry = ChatterCount {
            name: row.get(1)?,
            count: from_i64(row.get(2)?)?,
            color: row.get(3)?,
            roles: roles_from_bits(row.get(4)?),
        };
        match days.last_mut() {
            Some(day) if day.utc_day == utc_day => day.entries.push(entry),
            _ => days.push(ChatterDay {
                utc_day,
                entries: vec![entry],
            }),
        }
    }
    Ok(days)
}

fn roles_bits(roles: ChatRoles) -> i64 {
    [
        (roles.broadcaster, BROADCASTER),
        (roles.moderator, MODERATOR),
        (roles.vip, VIP),
        (roles.subscriber, SUBSCRIBER),
    ]
    .into_iter()
    .filter(|(on, _)| *on)
    .fold(0, |bits, (_, bit)| bits | bit)
}

fn roles_from_bits(bits: i64) -> ChatRoles {
    ChatRoles {
        broadcaster: bits & BROADCASTER != 0,
        moderator: bits & MODERATOR != 0,
        vip: bits & VIP != 0,
        subscriber: bits & SUBSCRIBER != 0,
    }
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
            let dir = std::env::temp_dir().join(format!("syon-widgets-{}-{n}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn file(&self) -> PathBuf {
            self.0.join("widgets.sqlite3")
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn chatter(name: &str, count: u64) -> ChatterCount {
        ChatterCount {
            name: name.to_owned(),
            count,
            color: None,
            roles: ChatRoles::default(),
        }
    }

    fn day(utc_day: i64, entries: Vec<ChatterCount>) -> ChatterDay {
        ChatterDay { utc_day, entries }
    }

    #[test]
    fn without_a_file_the_state_is_empty_and_nothing_is_created() {
        let dir = TempDir::new();
        let store = SqliteWidgetStateStore::new(dir.file(), 7);
        assert_eq!(store.load().unwrap(), WidgetPersistentState::default());
        assert!(!dir.file().exists());
    }

    #[test]
    fn widget_state_round_trips_counters_and_score() {
        let dir = TempDir::new();
        let state = WidgetPersistentState {
            deaths: 42,
            score: Score { wins: 7, losses: 3 },
            chatter_days: vec![day(
                20_000,
                vec![
                    ChatterCount {
                        name: "Ana".to_owned(),
                        count: 12,
                        color: Some("#ff4500".to_owned()),
                        roles: ChatRoles {
                            moderator: true,
                            subscriber: true,
                            ..ChatRoles::default()
                        },
                    },
                    chatter("Luis", 3),
                ],
            )],
        };
        SqliteWidgetStateStore::new(dir.file(), 7)
            .save(&state)
            .unwrap();

        // Un adaptador nuevo sobre el mismo archivo lee lo mismo: el estado es duradero.
        let reopened = SqliteWidgetStateStore::new(dir.file(), 7);
        assert_eq!(reopened.load().unwrap(), state);
        // Guardar de nuevo reemplaza el estado, no lo acumula.
        let changed = WidgetPersistentState {
            deaths: 43,
            ..state.clone()
        };
        reopened.save(&changed).unwrap();
        assert_eq!(reopened.load().unwrap(), changed);
    }

    #[test]
    fn chatter_counts_are_isolated_by_utc_day() {
        let dir = TempDir::new();
        let store = SqliteWidgetStateStore::new(dir.file(), 7);
        let state = WidgetPersistentState {
            chatter_days: vec![
                day(20_001, vec![chatter("Ana", 5)]),
                day(20_000, vec![chatter("Ana", 2), chatter("Luis", 9)]),
            ],
            ..WidgetPersistentState::default()
        };
        store.save(&state).unwrap();

        let loaded = store.load().unwrap();
        assert_eq!(loaded.chatter_days.len(), 2);
        // Salen ordenados por día y cada día conserva sus propias cuentas y su orden.
        assert_eq!(loaded.chatter_days[0].utc_day, 20_000);
        assert_eq!(
            loaded.chatter_days[0].entries,
            vec![chatter("Ana", 2), chatter("Luis", 9)]
        );
        assert_eq!(loaded.chatter_days[1].entries, vec![chatter("Ana", 5)]);
    }

    #[test]
    fn old_chatter_days_are_pruned() {
        let dir = TempDir::new();
        let store = SqliteWidgetStateStore::new(dir.file(), 7);
        let state = WidgetPersistentState {
            chatter_days: (0..9)
                .map(|n| day(20_000 + n, vec![chatter("Ana", 1)]))
                .collect(),
            ..WidgetPersistentState::default()
        };
        store.save(&state).unwrap();

        let days: Vec<i64> = store
            .load()
            .unwrap()
            .chatter_days
            .iter()
            .map(|d| d.utc_day)
            .collect();
        assert_eq!(days, (2..9).map(|n| 20_000 + n).collect::<Vec<_>>());

        // Con menos días de retención se conservan solo los más recientes, y cero cuenta como uno.
        let one = SqliteWidgetStateStore::new(dir.file(), 0);
        one.save(&state).unwrap();
        assert_eq!(one.load().unwrap().chatter_days.len(), 1);
        assert_eq!(one.load().unwrap().chatter_days[0].utc_day, 20_008);
    }

    #[test]
    fn failed_write_returns_store_error() {
        let dir = TempDir::new();
        // La carpeta del archivo es un archivo: no se puede crear la base.
        let blocker = dir.0.join("no-es-carpeta");
        fs::write(&blocker, "x").unwrap();
        let store = SqliteWidgetStateStore::new(blocker.join("widgets.sqlite3"), 7);
        let error = store.save(&WidgetPersistentState::default()).unwrap_err();
        assert!(matches!(error, WidgetStateError::Store(_)), "{error:?}");
        assert!(
            !error.to_string().contains(&*blocker.to_string_lossy()),
            "{error}"
        );
    }

    #[test]
    fn a_failed_write_keeps_the_previous_state() {
        let dir = TempDir::new();
        let store = SqliteWidgetStateStore::new(dir.file(), 7);
        let good = WidgetPersistentState {
            deaths: 5,
            ..WidgetPersistentState::default()
        };
        store.save(&good).unwrap();

        // Un contador que no cabe en SQLite y un día repetido se rechazan sin tocar lo guardado.
        let too_big = WidgetPersistentState {
            deaths: u64::MAX,
            ..WidgetPersistentState::default()
        };
        assert!(matches!(
            store.save(&too_big),
            Err(WidgetStateError::Store(_))
        ));
        let repeated = WidgetPersistentState {
            chatter_days: vec![day(1, vec![chatter("a", 1)]), day(1, vec![chatter("b", 1)])],
            ..WidgetPersistentState::default()
        };
        assert!(matches!(
            store.save(&repeated),
            Err(WidgetStateError::Store(_))
        ));
        assert_eq!(store.load().unwrap(), good);
    }

    #[test]
    fn a_file_that_is_not_sqlite_or_is_newer_is_an_error_and_is_never_overwritten() {
        let dir = TempDir::new();
        fs::write(dir.file(), b"esto no es una base de datos SQLite, es texto").unwrap();
        let before = fs::read(dir.file()).unwrap();
        let store = SqliteWidgetStateStore::new(dir.file(), 7);
        assert!(matches!(store.load(), Err(WidgetStateError::Store(_))));
        assert!(matches!(
            store.save(&WidgetPersistentState::default()),
            Err(WidgetStateError::Store(_))
        ));
        assert_eq!(fs::read(dir.file()).unwrap(), before);

        let newer = TempDir::new();
        let connection = Connection::open(newer.file()).unwrap();
        connection
            .execute_batch(&format!(
                "PRAGMA user_version = {}",
                WIDGETS_SCHEMA_VERSION + 1
            ))
            .unwrap();
        drop(connection);
        let store = SqliteWidgetStateStore::new(newer.file(), 7);
        let error = store.load().unwrap_err();
        assert!(error.to_string().contains("más nueva"), "{error}");
        assert!(matches!(
            store.save(&WidgetPersistentState::default()),
            Err(WidgetStateError::Store(_))
        ));
    }

    #[test]
    fn roles_survive_the_bit_encoding() {
        for bits in 0..16_i64 {
            assert_eq!(roles_bits(roles_from_bits(bits)), bits);
        }
        // Bits desconocidos de una versión posterior se ignoran al leer.
        assert_eq!(roles_from_bits(0b1_0000), ChatRoles::default());
    }
}
