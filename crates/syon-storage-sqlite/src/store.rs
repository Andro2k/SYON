use crate::db::{self, DbError};
use rusqlite::{Row, TransactionBehavior, params, types::ValueRef};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use syon_app::{
    RewardDisplay, RewardError, RewardKey, RewardMapping, RewardPosition, RewardStore,
    RewardStoreError, RewardsLoad,
};
use syon_domain::Platform;

/// Versión del esquema de `rewards.sqlite3`, guardada en `PRAGMA user_version`. Una base de una versión
/// posterior no se lee ni se sobrescribe.
pub const SCHEMA_VERSION: i64 = 1;

const CREATE_TABLE: &str = "CREATE TABLE IF NOT EXISTS rewards (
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
)";

const SELECT: &str = "SELECT position, platform, title, media, volume, scale, pos_kind, pos_x, \
    pos_y, duration_ms FROM rewards ORDER BY position";

const INSERT: &str = "INSERT INTO rewards (position, platform, title, media, volume, scale, \
    pos_kind, pos_x, pos_y, duration_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)";

/// Guarda las asociaciones de recompensas en un archivo SQLite cuya ruta recibe por constructor: este tipo
/// no consulta el sistema operativo para ubicarla. No guarda ninguna conexión: abre el archivo en cada
/// operación, así que es barato de clonar y varios procesos pueden usarlo (`syon rewards` mientras corre
/// `syon run`).
#[derive(Debug, Clone)]
pub struct SqliteRewardStore {
    path: PathBuf,
}

impl SqliteRewardStore {
    /// Crea el adaptador para el archivo `path`. No toca el disco hasta `load` o `save`.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Ruta del archivo.
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn error(&self, error: DbError) -> RewardStoreError {
        match error {
            DbError::Io(source) => RewardStoreError::Io {
                path: self.path.clone(),
                source,
            },
            DbError::Invalid(detail) => RewardStoreError::Invalid {
                path: self.path.clone(),
                detail,
            },
        }
    }

    fn read(&self) -> Result<RewardsLoad, DbError> {
        let Some(connection) = db::open_read_only(&self.path)? else {
            return Ok(RewardsLoad::default());
        };
        db::schema_version(&connection, SCHEMA_VERSION)?;
        if !connection.table_exists(None, "rewards")? {
            return Ok(RewardsLoad::default());
        }
        let mut statement = connection.prepare(SELECT)?;
        let mut rows = statement.query([])?;
        let mut load = RewardsLoad::default();
        while let Some(row) = rows.next()? {
            match RawRow::read(row)?.into_mapping() {
                Ok(mapping) => load.mappings.push(mapping),
                Err(warning) => load.warnings.push(warning),
            }
        }
        Ok(load)
    }

    fn write(&self, rows: &[WriteRow<'_>]) -> Result<(), DbError> {
        let mut connection = db::open_read_write(&self.path)?;
        // Todo en una transacción: si algo falla, `Drop` la deshace y las asociaciones anteriores siguen.
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        db::schema_version(&transaction, SCHEMA_VERSION)?;
        transaction.execute_batch(CREATE_TABLE)?;
        transaction.execute("DELETE FROM rewards", [])?;
        {
            let mut insert = transaction.prepare(INSERT)?;
            for (position, row) in (0_i64..).zip(rows) {
                insert.execute(params![
                    position,
                    row.platform,
                    row.title,
                    row.media,
                    row.volume,
                    row.scale,
                    row.position_kind,
                    row.x,
                    row.y,
                    row.duration_ms,
                ])?;
            }
        }
        transaction.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION}"))?;
        transaction.commit()?;
        Ok(())
    }
}

impl RewardStore for SqliteRewardStore {
    fn load(&self) -> Result<RewardsLoad, RewardStoreError> {
        self.read().map_err(|error| self.error(error))
    }

    fn save(&self, mappings: &[RewardMapping]) -> Result<(), RewardStoreError> {
        let rows = mappings
            .iter()
            .map(WriteRow::from_mapping)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| self.error(error))?;
        self.write(&rows).map_err(|error| self.error(error))
    }
}

/// Una asociación lista para escribir, con los valores en los tipos de las columnas.
struct WriteRow<'a> {
    platform: &'static str,
    title: &'a str,
    media: &'a str,
    volume: f64,
    scale: f64,
    position_kind: &'static str,
    x: Option<i64>,
    y: Option<i64>,
    duration_ms: Option<i64>,
}

impl<'a> WriteRow<'a> {
    fn from_mapping(mapping: &'a RewardMapping) -> Result<Self, DbError> {
        let media = mapping.media().to_str().ok_or_else(|| {
            DbError::Invalid("la ruta del medio no es texto UTF-8 y no se puede guardar".to_owned())
        })?;
        let display = mapping.display();
        let (position_kind, x, y) = match display.position {
            RewardPosition::At { x, y } => ("at", Some(i64::from(x)), Some(i64::from(y))),
            RewardPosition::Random => ("random", None, None),
        };
        // Se guarda en milisegundos, con un mínimo de uno para que una duración distinta de cero no
        // vuelva como cero (y como inválida) al cargar.
        let duration_ms = display
            .duration
            .map(|duration| {
                i64::try_from(duration.as_millis().max(1))
                    .map_err(|_| DbError::Invalid("la duración es demasiado larga".to_owned()))
            })
            .transpose()?;
        Ok(Self {
            platform: platform_text(mapping.key().platform()),
            title: mapping.key().title(),
            media,
            volume: f64::from(display.volume),
            scale: f64::from(display.scale),
            position_kind,
            x,
            y,
            duration_ms,
        })
    }
}

fn platform_text(platform: Platform) -> &'static str {
    match platform {
        Platform::Kick => "kick",
        Platform::Twitch => "twitch",
    }
}

/// Una fila tal como está en el archivo. Cada columna se lee sin fallar por su tipo: un valor que no
/// sirve invalida esa asociación, no la carga entera.
struct RawRow {
    position: i64,
    platform: Option<String>,
    title: Option<String>,
    media: Option<String>,
    volume: Option<f64>,
    scale: Option<f64>,
    position_kind: Option<String>,
    x: Option<i64>,
    y: Option<i64>,
    duration_ms: Option<i64>,
}

impl RawRow {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            position: integer(row.get_ref(0)?).unwrap_or(0),
            platform: text(row.get_ref(1)?),
            title: text(row.get_ref(2)?),
            media: text(row.get_ref(3)?),
            volume: real(row.get_ref(4)?),
            scale: real(row.get_ref(5)?),
            position_kind: text(row.get_ref(6)?),
            x: integer(row.get_ref(7)?),
            y: integer(row.get_ref(8)?),
            duration_ms: integer(row.get_ref(9)?),
        })
    }

    /// Aviso de una asociación descartada: en español, con el número de fila y el título (que escribió la
    /// persona), pero sin la ruta del medio.
    fn warning(&self, reason: &str) -> String {
        let number = self.position;
        match &self.title {
            Some(title) => format!("recompensa {number} ({title:?}): {reason}"),
            None => format!("recompensa {number}: {reason}"),
        }
    }

    fn into_mapping(self) -> Result<RewardMapping, String> {
        let platform = match self.platform.as_deref() {
            Some("kick") => Platform::Kick,
            Some("twitch") => Platform::Twitch,
            _ => return Err(self.warning("la plataforma es desconocida")),
        };
        let title = self
            .title
            .as_deref()
            .ok_or_else(|| self.warning("falta el título o no es texto"))?;
        let key =
            RewardKey::new(platform, title).map_err(|error| self.warning(&error.to_string()))?;
        let media = self
            .media
            .as_deref()
            .ok_or_else(|| self.warning("falta el archivo del medio o no es texto"))?;
        let volume = self
            .volume
            .ok_or_else(|| self.warning("el volumen falta o no es un número"))?;
        let scale = self
            .scale
            .ok_or_else(|| self.warning("la escala falta o no es un número"))?;
        let position = match self.position_kind.as_deref() {
            Some("at") => match (
                self.x.and_then(|x| i32::try_from(x).ok()),
                self.y.and_then(|y| i32::try_from(y).ok()),
            ) {
                (Some(x), Some(y)) => RewardPosition::At { x, y },
                _ => return Err(self.warning("la posición no es válida")),
            },
            Some("random") => RewardPosition::Random,
            _ => return Err(self.warning("el tipo de posición es desconocido")),
        };
        let duration = match self.duration_ms {
            None => None,
            Some(ms) => match u64::try_from(ms) {
                Ok(ms) => Some(Duration::from_millis(ms)),
                Err(_) => return Err(self.warning("la duración es negativa")),
            },
        };
        let display = RewardDisplay {
            volume: volume as f32,
            scale: scale as f32,
            position,
            duration,
        };
        RewardMapping::new(key, PathBuf::from(media), display).map_err(|error| match error {
            // El error trae la ruta; el aviso no.
            RewardError::UnsupportedMedia { .. } => self.warning(
                "la extensión del archivo no es la de una imagen, un vídeo ni un audio admitidos",
            ),
            other => self.warning(&other.to_string()),
        })
    }
}

fn text(value: ValueRef<'_>) -> Option<String> {
    match value {
        ValueRef::Text(bytes) => std::str::from_utf8(bytes).ok().map(str::to_owned),
        _ => None,
    }
}

fn real(value: ValueRef<'_>) -> Option<f64> {
    match value {
        ValueRef::Real(number) => Some(number),
        ValueRef::Integer(number) => Some(number as f64),
        _ => None,
    }
}

fn integer(value: ValueRef<'_>) -> Option<i64> {
    match value {
        ValueRef::Integer(number) => Some(number),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;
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
            let dir = std::env::temp_dir().join(format!("syon-sqlite-{}-{n}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn file(&self) -> PathBuf {
            self.0.join("rewards.sqlite3")
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn mapping(
        platform: Platform,
        title: &str,
        media: &str,
        display: RewardDisplay,
    ) -> RewardMapping {
        let key = RewardKey::new(platform, title).unwrap();
        RewardMapping::new(key, PathBuf::from(media), display).unwrap()
    }

    fn simple(title: &str) -> RewardMapping {
        mapping(
            Platform::Kick,
            title,
            "/medios/a.png",
            RewardDisplay::default(),
        )
    }

    fn titles(load: &RewardsLoad) -> Vec<&str> {
        load.mappings.iter().map(|m| m.key().title()).collect()
    }

    /// Escribe una fila tal cual, saltándose el adaptador, para probar lo que haya en un archivo ajeno.
    fn insert_raw(path: &Path, values: &str) {
        Connection::open(path)
            .unwrap()
            .execute(&format!("INSERT INTO rewards VALUES ({values})"), [])
            .unwrap();
    }

    #[test]
    fn sin_archivo_la_carga_es_vacia_y_no_se_crea_nada() {
        let dir = TempDir::new();
        let store = SqliteRewardStore::new(dir.file());
        let load = store.load().unwrap();
        assert!(load.mappings.is_empty() && load.warnings.is_empty());
        assert!(!dir.file().exists());
    }

    #[test]
    fn guardar_y_cargar_conserva_todo_y_el_orden() {
        let dir = TempDir::new();
        let store = SqliteRewardStore::new(dir.file());
        let saved = vec![
            mapping(
                Platform::Twitch,
                "Hidratarse",
                "/medios/agua.MP4",
                RewardDisplay {
                    volume: 0.25,
                    scale: 1.5,
                    position: RewardPosition::At { x: -40, y: 300 },
                    duration: None,
                },
            ),
            mapping(
                Platform::Kick,
                "  Saludo  ",
                "C:\\medios\\hola.gif",
                RewardDisplay {
                    volume: 0.0,
                    scale: 0.5,
                    position: RewardPosition::Random,
                    duration: Some(Duration::from_millis(7500)),
                },
            ),
            mapping(
                Platform::Kick,
                "Música ñandú",
                "/medios/tema.mp3",
                RewardDisplay::default(),
            ),
        ];
        store.save(&saved).unwrap();
        let load = store.load().unwrap();
        assert_eq!(load.mappings, saved);
        assert!(load.warnings.is_empty(), "{:?}", load.warnings);
        assert_eq!(titles(&load), ["Hidratarse", "Saludo", "Música ñandú"]);
    }

    #[test]
    fn guardar_reemplaza_las_asociaciones_anteriores() {
        let dir = TempDir::new();
        let store = SqliteRewardStore::new(dir.file());
        store.save(&[simple("Una"), simple("Dos")]).unwrap();
        store.save(&[simple("Tres")]).unwrap();
        assert_eq!(titles(&store.load().unwrap()), ["Tres"]);
        store.save(&[]).unwrap();
        assert!(store.load().unwrap().mappings.is_empty());
    }

    #[test]
    fn guardar_crea_la_carpeta_que_falte() {
        let dir = TempDir::new();
        let path = dir.0.join("data").join("rewards.sqlite3");
        let store = SqliteRewardStore::new(&path);
        store.save(&[simple("Una")]).unwrap();
        assert_eq!(titles(&store.load().unwrap()), ["Una"]);
    }

    #[test]
    fn una_asociacion_invalida_se_descarta_sin_perder_las_demas() {
        let dir = TempDir::new();
        let store = SqliteRewardStore::new(dir.file());
        store.save(&[simple("Buena uno")]).unwrap();
        let path = dir.file();
        // Cada fila tiene un problema distinto.
        insert_raw(
            &path,
            "10, 'youtube', 'Plataforma', '/m/a.png', 1.0, 1.0, 'at', 0, 0, NULL",
        );
        insert_raw(
            &path,
            "11, 'kick', '   ', '/m/a.png', 1.0, 1.0, 'at', 0, 0, NULL",
        );
        insert_raw(
            &path,
            "12, 'kick', 'Extensión', '/m/a.exe', 1.0, 1.0, 'at', 0, 0, NULL",
        );
        insert_raw(
            &path,
            "13, 'kick', 'Volumen', '/m/a.png', 5.0, 1.0, 'at', 0, 0, NULL",
        );
        insert_raw(
            &path,
            "14, 'kick', 'Escala', '/m/a.png', 1.0, 0.0, 'at', 0, 0, NULL",
        );
        insert_raw(
            &path,
            "15, 'kick', 'Texto', '/m/a.png', 'alto', 1.0, 'at', 0, 0, NULL",
        );
        insert_raw(
            &path,
            "16, 'kick', 'Posición', '/m/a.png', 1.0, 1.0, 'centro', 0, 0, NULL",
        );
        insert_raw(
            &path,
            "17, 'kick', 'Fuera', '/m/a.png', 1.0, 1.0, 'at', 99999999999, 0, NULL",
        );
        insert_raw(
            &path,
            "18, 'kick', 'Negativa', '/m/a.png', 1.0, 1.0, 'at', 0, 0, -5",
        );
        insert_raw(
            &path,
            "19, 'kick', 'Cero', '/m/a.png', 1.0, 1.0, 'at', 0, 0, 0",
        );
        insert_raw(
            &path,
            "20, 'kick', 'Duración de vídeo', '/m/a.mp4', 1.0, 1.0, 'at', 0, 0, 3000",
        );
        insert_raw(
            &path,
            "21, 'twitch', 'Buena dos', '/m/b.webm', 0.5, 2.0, 'random', NULL, NULL, NULL",
        );

        let load = store.load().unwrap();
        assert_eq!(titles(&load), ["Buena uno", "Buena dos"]);
        assert_eq!(load.warnings.len(), 11, "{:#?}", load.warnings);
        let joined = load.warnings.join("\n");
        for expected in [
            "plataforma",
            "vacío",
            "extensión",
            "volumen",
            "escala",
            "no es un número",
            "tipo de posición",
            "posición no es válida",
            "negativa",
            "mayor que cero",
            "solo se puede indicar para una imagen",
        ] {
            assert!(
                joined.contains(expected),
                "falta {expected:?} en:\n{joined}"
            );
        }
    }

    #[test]
    fn los_avisos_nombran_la_fila_y_el_titulo_pero_no_la_ruta() {
        let dir = TempDir::new();
        let store = SqliteRewardStore::new(dir.file());
        store.save(&[]).unwrap();
        insert_raw(
            &dir.file(),
            "7, 'kick', 'Secreta', '/home/privado/virus.exe', 1.0, 1.0, 'at', 0, 0, NULL",
        );
        let load = store.load().unwrap();
        assert_eq!(load.warnings.len(), 1);
        let warning = &load.warnings[0];
        assert!(
            warning.contains("recompensa 7") && warning.contains("\"Secreta\""),
            "{warning}"
        );
        assert!(
            !warning.contains("privado") && !warning.contains("virus"),
            "{warning}"
        );
    }

    #[test]
    fn el_titulo_de_un_aviso_no_deja_pasar_caracteres_de_control() {
        let dir = TempDir::new();
        let store = SqliteRewardStore::new(dir.file());
        store.save(&[]).unwrap();
        insert_raw(
            &dir.file(),
            "1, 'otra', char(27) || '[31mrojo', '/m/a.png', 1.0, 1.0, 'at', 0, 0, NULL",
        );
        let load = store.load().unwrap();
        assert!(!load.warnings[0].contains('\x1b'), "{:?}", load.warnings[0]);
    }

    #[test]
    fn un_archivo_que_no_es_sqlite_da_error_y_nunca_se_toca() {
        let dir = TempDir::new();
        let content =
            b"esto no es una base de datos SQLite, ni de lejos; solo texto suelto".to_vec();
        fs::write(dir.file(), &content).unwrap();
        let store = SqliteRewardStore::new(dir.file());
        assert!(matches!(
            store.load(),
            Err(RewardStoreError::Invalid { .. })
        ));
        assert!(matches!(
            store.save(&[simple("Una")]),
            Err(RewardStoreError::Invalid { .. })
        ));
        assert_eq!(fs::read(dir.file()).unwrap(), content);
        let message = store.load().unwrap_err().to_string();
        assert!(!message.contains("texto suelto"), "{message}");
    }

    #[test]
    fn un_esquema_mas_nuevo_da_error_y_nunca_se_sobrescribe() {
        let dir = TempDir::new();
        let store = SqliteRewardStore::new(dir.file());
        store.save(&[simple("Una")]).unwrap();
        Connection::open(dir.file())
            .unwrap()
            .execute_batch(&format!("PRAGMA user_version = {}", SCHEMA_VERSION + 1))
            .unwrap();
        let before = fs::read(dir.file()).unwrap();
        let load_error = store.load().unwrap_err();
        assert!(
            matches!(load_error, RewardStoreError::Invalid { .. }),
            "{load_error}"
        );
        assert!(load_error.to_string().contains("más nueva"), "{load_error}");
        assert!(matches!(
            store.save(&[simple("Dos")]),
            Err(RewardStoreError::Invalid { .. })
        ));
        assert_eq!(fs::read(dir.file()).unwrap(), before);
    }

    #[test]
    fn un_fallo_a_mitad_de_guardar_deja_las_asociaciones_anteriores() {
        let dir = TempDir::new();
        let store = SqliteRewardStore::new(dir.file());
        store
            .save(&[simple("Vieja uno"), simple("Vieja dos")])
            .unwrap();
        // El disparador hace fallar la inserción de un título concreto, cuando el DELETE ya se ejecutó.
        Connection::open(dir.file())
            .unwrap()
            .execute_batch(
                "CREATE TRIGGER falla BEFORE INSERT ON rewards WHEN NEW.title = 'Bomba' \
                 BEGIN SELECT RAISE(ABORT, 'no'); END",
            )
            .unwrap();
        let result = store.save(&[simple("Nueva"), simple("Bomba")]);
        assert!(result.is_err());
        assert_eq!(titles(&store.load().unwrap()), ["Vieja uno", "Vieja dos"]);
    }

    #[test]
    fn la_duracion_se_guarda_en_milisegundos_con_un_minimo_de_uno() {
        let dir = TempDir::new();
        let store = SqliteRewardStore::new(dir.file());
        let image = |duration| {
            mapping(
                Platform::Kick,
                "Imagen",
                "/m/a.png",
                RewardDisplay {
                    duration: Some(duration),
                    ..RewardDisplay::default()
                },
            )
        };
        store.save(&[image(Duration::from_micros(300))]).unwrap();
        let load = store.load().unwrap();
        assert!(load.warnings.is_empty(), "{:?}", load.warnings);
        assert_eq!(
            load.mappings[0].display().duration,
            Some(Duration::from_millis(1))
        );
    }

    #[cfg(unix)]
    #[test]
    fn una_ruta_que_no_es_utf8_no_se_guarda_y_lo_anterior_sigue() {
        use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
        let dir = TempDir::new();
        let store = SqliteRewardStore::new(dir.file());
        store.save(&[simple("Anterior")]).unwrap();
        let path = PathBuf::from(OsStr::from_bytes(b"/medios/\xff\xfe.png"));
        let key = RewardKey::new(Platform::Kick, "Rara").unwrap();
        let odd = RewardMapping::new(key, path, RewardDisplay::default()).unwrap();
        let error = store.save(&[odd]).unwrap_err();
        assert!(matches!(error, RewardStoreError::Invalid { .. }), "{error}");
        assert_eq!(titles(&store.load().unwrap()), ["Anterior"]);
    }

    #[test]
    fn cargar_no_modifica_el_archivo() {
        let dir = TempDir::new();
        let store = SqliteRewardStore::new(dir.file());
        store.save(&[simple("Una")]).unwrap();
        let before = fs::read(dir.file()).unwrap();
        store.load().unwrap();
        assert_eq!(fs::read(dir.file()).unwrap(), before);
        let names: Vec<_> = fs::read_dir(&dir.0)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names.len(), 1, "quedó un archivo auxiliar: {names:?}");
    }

    #[test]
    fn una_base_valida_sin_la_tabla_carga_vacia_y_se_puede_guardar_encima() {
        let dir = TempDir::new();
        Connection::open(dir.file())
            .unwrap()
            .execute_batch("CREATE TABLE otra (x INTEGER)")
            .unwrap();
        let store = SqliteRewardStore::new(dir.file());
        assert!(store.load().unwrap().mappings.is_empty());
        store.save(&[simple("Una")]).unwrap();
        assert_eq!(titles(&store.load().unwrap()), ["Una"]);
    }

    #[test]
    fn las_claves_repetidas_se_cargan_tal_cual_y_el_libro_se_queda_con_la_primera() {
        let dir = TempDir::new();
        let store = SqliteRewardStore::new(dir.file());
        store
            .save(&[
                mapping(
                    Platform::Kick,
                    "Igual",
                    "/m/uno.png",
                    RewardDisplay::default(),
                ),
                mapping(
                    Platform::Kick,
                    "IGUAL",
                    "/m/dos.png",
                    RewardDisplay::default(),
                ),
            ])
            .unwrap();
        let load = store.load().unwrap();
        assert_eq!(load.mappings.len(), 2);
        let (book, repeated) = syon_app::RewardBook::from_mappings(load.mappings);
        assert_eq!(book.len(), 1);
        assert_eq!(repeated.len(), 1);
        assert_eq!(book.mappings()[0].media(), Path::new("/m/uno.png"));
    }
}
