use crate::db::{self, DbError};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use std::path::{Path, PathBuf};
use syon_app::{AvatarFormat, AvatarKey, AvatarStore, AvatarStoreError, StoredAvatar};
use syon_domain::{Platform, Timestamp};

/// Versión del esquema de `avatars.sqlite3`, guardada en `PRAGMA user_version`. Una base de una versión posterior no se
/// lee ni se sobrescribe.
pub const AVATARS_SCHEMA_VERSION: i64 = 1;

const CREATE_TABLES: &str = "CREATE TABLE IF NOT EXISTS avatars (
    platform TEXT NOT NULL,
    user_id TEXT NOT NULL,
    source_url TEXT NOT NULL,
    format TEXT NOT NULL,
    image BLOB NOT NULL,
    fetched_at INTEGER NOT NULL,
    PRIMARY KEY (platform, user_id)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS avatars_fetched_at ON avatars (fetched_at)";

/// Guarda los avatares de los usuarios del chat en `avatars.sqlite3` (ADR-0043): una fila por plataforma y usuario, con
/// la imagen como BLOB. Como los demás almacenes SQLite, abre el archivo en cada operación y no guarda ninguna
/// conexión. Guardar de nuevo al mismo usuario sustituye su fila. No hay triggers: la limpieza es [`AvatarStore::prune`].
#[derive(Debug, Clone)]
pub struct SqliteAvatarStore {
    path: PathBuf,
}

impl SqliteAvatarStore {
    /// Crea el adaptador para el archivo `path`. No toca el disco hasta `load`, `save` o `prune`.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Ruta del archivo.
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn read(&self, key: &AvatarKey) -> Result<Option<StoredAvatar>, DbError> {
        let Some(connection) = db::open_read_only(&self.path)? else {
            return Ok(None);
        };
        db::schema_version(&connection, AVATARS_SCHEMA_VERSION)?;
        if !connection.table_exists(None, "avatars")? {
            return Ok(None);
        }
        let row = connection
            .query_row(
                "SELECT source_url, format, image, fetched_at FROM avatars \
                 WHERE platform = ?1 AND user_id = ?2",
                params![platform_name(key.platform()), key.user_id()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Vec<u8>>(2)?,
                        row.get::<_, i64>(3)?,
                    ))
                },
            )
            .optional()?;
        let Some((source_url, format, bytes, fetched_at)) = row else {
            return Ok(None);
        };
        let format = AvatarFormat::parse(&format).ok_or_else(|| {
            DbError::Invalid("la base de datos trae un formato de imagen desconocido".to_owned())
        })?;
        let avatar = StoredAvatar::new(
            &source_url,
            format,
            bytes,
            Timestamp::from_unix_ms(fetched_at),
        )
        .map_err(|_| {
            DbError::Invalid("la base de datos trae una imagen que no sirve".to_owned())
        })?;
        Ok(Some(avatar))
    }

    fn write(&self, key: &AvatarKey, avatar: &StoredAvatar) -> Result<(), DbError> {
        let mut connection = db::open_read_write(&self.path)?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        db::schema_version(&transaction, AVATARS_SCHEMA_VERSION)?;
        transaction.execute_batch(CREATE_TABLES)?;
        transaction.execute(
            "INSERT INTO avatars (platform, user_id, source_url, format, image, fetched_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
             ON CONFLICT (platform, user_id) DO UPDATE SET \
                 source_url = excluded.source_url, format = excluded.format, \
                 image = excluded.image, fetched_at = excluded.fetched_at",
            params![
                platform_name(key.platform()),
                key.user_id(),
                avatar.source_url(),
                avatar.format().as_str(),
                avatar.bytes(),
                avatar.fetched_at().as_unix_ms(),
            ],
        )?;
        transaction.execute_batch(&format!("PRAGMA user_version = {AVATARS_SCHEMA_VERSION}"))?;
        transaction.commit()?;
        Ok(())
    }

    fn remove_older_than(&self, cutoff: Timestamp) -> Result<usize, DbError> {
        // Sin archivo no hay nada que limpiar, y no se crea uno solo para eso.
        let Some(connection) = db::open_read_only(&self.path)? else {
            return Ok(0);
        };
        db::schema_version(&connection, AVATARS_SCHEMA_VERSION)?;
        if !connection.table_exists(None, "avatars")? {
            return Ok(0);
        }
        drop(connection);
        let mut connection = db::open_read_write(&self.path)?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let removed = transaction.execute(
            "DELETE FROM avatars WHERE fetched_at < ?1",
            params![cutoff.as_unix_ms()],
        )?;
        transaction.commit()?;
        Ok(removed)
    }
}

impl AvatarStore for SqliteAvatarStore {
    fn load(&self, key: &AvatarKey) -> Result<Option<StoredAvatar>, AvatarStoreError> {
        self.read(key).map_err(store_error)
    }

    fn save(&self, key: &AvatarKey, avatar: &StoredAvatar) -> Result<(), AvatarStoreError> {
        self.write(key, avatar).map_err(store_error)
    }

    fn prune(&self, cutoff: Timestamp) -> Result<usize, AvatarStoreError> {
        self.remove_older_than(cutoff).map_err(store_error)
    }
}

/// Nombre con el que se guarda cada plataforma.
const fn platform_name(platform: Platform) -> &'static str {
    match platform {
        Platform::Kick => "kick",
        Platform::Twitch => "twitch",
        Platform::YouTube => "youtube",
    }
}

/// Traduce el fallo de bajo nivel al error del puerto, sin la ruta del archivo.
fn store_error(error: DbError) -> AvatarStoreError {
    AvatarStoreError::Store(match error {
        DbError::Io(source) => format!("error de acceso a la base de datos: {source}"),
        DbError::Invalid(detail) => detail,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;
    use std::{
        fs,
        sync::atomic::{AtomicU32, Ordering},
    };
    use syon_app::{AVATAR_KEEP_FOR_MS, prune_cutoff};

    /// Carpeta temporal única que se borra al soltarla (sin dependencias de prueba).
    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            static COUNTER: AtomicU32 = AtomicU32::new(0);
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("syon-avatars-{}-{n}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn file(&self) -> PathBuf {
            self.0.join("avatars.sqlite3")
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn key(platform: Platform, id: &str) -> AvatarKey {
        AvatarKey::new(platform, id).expect("id válido")
    }

    fn avatar(bytes: &[u8], fetched_at: i64) -> StoredAvatar {
        StoredAvatar::new(
            "https://files.kick.com/a.png",
            AvatarFormat::Png,
            bytes.to_vec(),
            Timestamp::from_unix_ms(fetched_at),
        )
        .expect("avatar válido")
    }

    #[test]
    fn sin_archivo_no_hay_avatar_y_no_se_crea_nada() {
        let dir = TempDir::new();
        let store = SqliteAvatarStore::new(dir.file());
        assert_eq!(store.load(&key(Platform::Kick, "1")).unwrap(), None);
        assert_eq!(store.prune(Timestamp::from_unix_ms(i64::MAX)).unwrap(), 0);
        assert!(!dir.file().exists());
    }

    #[test]
    fn un_avatar_guardado_se_lee_igual() {
        let dir = TempDir::new();
        let store = SqliteAvatarStore::new(dir.file());
        let saved = StoredAvatar::new(
            "https://static-cdn.jtvnw.net/jtv_user_pictures/x-70x70.jpeg",
            AvatarFormat::Jpeg,
            vec![0xff, 0xd8, 0xff, 0, 1, 2],
            Timestamp::from_unix_ms(1_700_000_000_000),
        )
        .unwrap();
        store.save(&key(Platform::Twitch, "12826"), &saved).unwrap();
        assert_eq!(
            store.load(&key(Platform::Twitch, "12826")).unwrap(),
            Some(saved)
        );
    }

    #[test]
    fn guardar_de_nuevo_al_mismo_usuario_sustituye_su_avatar() {
        let dir = TempDir::new();
        let store = SqliteAvatarStore::new(dir.file());
        let who = key(Platform::Kick, "7");
        store.save(&who, &avatar(&[1], 10)).unwrap();
        store.save(&who, &avatar(&[2, 2], 20)).unwrap();
        assert_eq!(store.load(&who).unwrap(), Some(avatar(&[2, 2], 20)));
        let rows: i64 = Connection::open(dir.file())
            .unwrap()
            .query_row("SELECT COUNT(*) FROM avatars", [], |row| row.get(0))
            .unwrap();
        assert_eq!(rows, 1);
    }

    #[test]
    fn el_mismo_id_en_otra_plataforma_es_otro_usuario() {
        let dir = TempDir::new();
        let store = SqliteAvatarStore::new(dir.file());
        store
            .save(&key(Platform::Kick, "5"), &avatar(&[1], 1))
            .unwrap();
        store
            .save(&key(Platform::Twitch, "5"), &avatar(&[2], 1))
            .unwrap();
        assert_eq!(
            store.load(&key(Platform::Kick, "5")).unwrap(),
            Some(avatar(&[1], 1))
        );
        assert_eq!(
            store.load(&key(Platform::Twitch, "5")).unwrap(),
            Some(avatar(&[2], 1))
        );
        assert_eq!(store.load(&key(Platform::Kick, "6")).unwrap(), None);
    }

    #[test]
    fn la_limpieza_borra_solo_lo_anterior_al_corte() {
        let dir = TempDir::new();
        let store = SqliteAvatarStore::new(dir.file());
        let now = Timestamp::from_unix_ms(100 * AVATAR_KEEP_FOR_MS);
        let cutoff = prune_cutoff(now);
        let old = cutoff.as_unix_ms() - 1;
        let edge = cutoff.as_unix_ms();
        store
            .save(&key(Platform::Kick, "old"), &avatar(&[1], old))
            .unwrap();
        store
            .save(&key(Platform::Kick, "edge"), &avatar(&[2], edge))
            .unwrap();
        store
            .save(
                &key(Platform::Twitch, "new"),
                &avatar(&[3], now.as_unix_ms()),
            )
            .unwrap();

        assert_eq!(store.prune(cutoff).unwrap(), 1);
        assert_eq!(store.load(&key(Platform::Kick, "old")).unwrap(), None);
        assert!(store.load(&key(Platform::Kick, "edge")).unwrap().is_some());
        assert!(store.load(&key(Platform::Twitch, "new")).unwrap().is_some());
        assert_eq!(store.prune(cutoff).unwrap(), 0);
    }

    #[test]
    fn un_archivo_que_no_es_sqlite_o_es_mas_nuevo_da_error_y_no_se_sobrescribe() {
        let dir = TempDir::new();
        fs::write(dir.file(), b"esto no es una base de datos SQLite, es texto").unwrap();
        let before = fs::read(dir.file()).unwrap();
        let store = SqliteAvatarStore::new(dir.file());
        let who = key(Platform::Kick, "1");
        assert!(matches!(store.load(&who), Err(AvatarStoreError::Store(_))));
        assert!(matches!(
            store.save(&who, &avatar(&[1], 1)),
            Err(AvatarStoreError::Store(_))
        ));
        assert_eq!(fs::read(dir.file()).unwrap(), before);

        let newer = TempDir::new();
        let connection = Connection::open(newer.file()).unwrap();
        connection
            .execute_batch(&format!(
                "PRAGMA user_version = {}",
                AVATARS_SCHEMA_VERSION + 1
            ))
            .unwrap();
        drop(connection);
        let store = SqliteAvatarStore::new(newer.file());
        let error = store.load(&who).unwrap_err();
        assert!(error.to_string().contains("más nueva"), "{error}");
        assert!(matches!(
            store.prune(Timestamp::from_unix_ms(0)),
            Err(AvatarStoreError::Store(_))
        ));
    }

    #[test]
    fn un_formato_desconocido_en_la_base_es_un_error_y_no_un_avatar() {
        let dir = TempDir::new();
        let store = SqliteAvatarStore::new(dir.file());
        let who = key(Platform::Kick, "9");
        store.save(&who, &avatar(&[1], 1)).unwrap();
        Connection::open(dir.file())
            .unwrap()
            .execute("UPDATE avatars SET format = 'bmp'", [])
            .unwrap();
        assert!(matches!(store.load(&who), Err(AvatarStoreError::Store(_))));
    }
}
