//! Apertura de conexiones y control de la versión del esquema, comunes a los almacenes SQLite.

use rusqlite::{Connection, ErrorCode, OpenFlags};
use std::{fs, io, path::Path, time::Duration};

/// Cuánto espera una operación a que otro proceso suelte la base de datos (por ejemplo, `syon rewards`
/// mientras `syon run` la lee).
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// Fallo de bajo nivel de una base de datos, sin la ruta: cada almacén lo traduce a su error.
#[derive(Debug)]
pub(crate) enum DbError {
    /// No se pudo leer o escribir.
    Io(io::Error),
    /// El archivo existe pero su contenido no sirve; nunca se sobrescribe. El texto no copia datos.
    Invalid(String),
}

impl From<rusqlite::Error> for DbError {
    fn from(error: rusqlite::Error) -> Self {
        match &error {
            rusqlite::Error::SqliteFailure(failure, _) => match failure.code {
                ErrorCode::NotADatabase => {
                    Self::Invalid("el archivo no es una base de datos SQLite".to_owned())
                }
                ErrorCode::DatabaseCorrupt => {
                    Self::Invalid("la base de datos está dañada".to_owned())
                }
                _ => Self::Io(io::Error::other(error)),
            },
            rusqlite::Error::SqlInputError { msg, .. } => {
                Self::Invalid(format!("el esquema no es el esperado: {msg}"))
            }
            _ => Self::Io(io::Error::other(error)),
        }
    }
}

impl From<io::Error> for DbError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Abre la base de datos solo para leer. Devuelve `None` si el archivo no existe, sin crearlo.
pub(crate) fn open_read_only(path: &Path) -> Result<Option<Connection>, DbError> {
    match fs::metadata(path) {
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(DbError::Io(error)),
    }
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    connection.busy_timeout(BUSY_TIMEOUT)?;
    Ok(Some(connection))
}

/// Abre la base de datos para escribir y la crea, con su carpeta, si no existe.
pub(crate) fn open_read_write(path: &Path) -> Result<Connection, DbError> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    connection.busy_timeout(BUSY_TIMEOUT)?;
    Ok(connection)
}

/// Versión del esquema guardada en la cabecera (`PRAGMA user_version`; 0 en una base nueva). Falla con
/// [`DbError::Invalid`] si la base es de una versión posterior a `supported`: un SYON más viejo no
/// interpreta ni sobrescribe lo que escribió uno más nuevo.
pub(crate) fn schema_version(connection: &Connection, supported: i64) -> Result<i64, DbError> {
    let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version > supported {
        return Err(DbError::Invalid(format!(
            "el esquema es de una versión más nueva ({version}) que la que entiende esta SYON ({supported})"
        )));
    }
    Ok(version)
}
