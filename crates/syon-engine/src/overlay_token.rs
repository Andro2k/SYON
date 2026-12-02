use crate::AppPaths;
use std::{
    error::Error,
    fmt,
    fs::{self, File},
    io::{self, Write},
    path::Path,
};
use syon_app::OverlayToken;

/// Bytes aleatorios de un token: 128 bits.
const TOKEN_BYTES: usize = 16;

/// No se pudo leer o escribir el archivo del token. Nunca incluye el token.
#[derive(Debug)]
pub enum OverlayTokenFileError {
    /// Fallo de entrada y salida con el archivo del token.
    Io {
        /// Qué se intentaba hacer, en español y en infinitivo.
        action: &'static str,
        /// Error original del sistema.
        source: io::Error,
    },
}

impl fmt::Display for OverlayTokenFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { action, source } => {
                write!(f, "no se pudo {action} el token del overlay: {source}")
            }
        }
    }
}

impl Error for OverlayTokenFileError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
        }
    }
}

/// Lee el token de los overlays o crea uno nuevo.
///
/// Con `regenerate` a `false` reutiliza el token guardado; si el archivo no existe o su contenido no es un
/// token válido, crea otro. Con `regenerate` a `true` lo reemplaza siempre, lo que invalida las URL que
/// ya estén pegadas en OBS. Son 128 bits aleatorios en 32 caracteres hexadecimales; el archivo se
/// reemplaza de forma atómica y, en Unix, queda legible solo por su dueño.
pub fn load_or_create(
    paths: &AppPaths,
    regenerate: bool,
) -> Result<OverlayToken, OverlayTokenFileError> {
    let path = paths.overlay_token_file();
    if !regenerate {
        match fs::read_to_string(&path) {
            Ok(text) => match OverlayToken::new(text.trim().to_owned()) {
                Ok(token) => return Ok(token),
                Err(_) => {
                    log::warn!("overlay: el archivo del token no es válido; se crea uno nuevo")
                }
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(source) => {
                return Err(OverlayTokenFileError::Io {
                    action: "leer",
                    source,
                });
            }
        }
    }
    let token = generate();
    write_private_atomic(&path, token.expose_secret()).map_err(|source| {
        OverlayTokenFileError::Io {
            action: "guardar",
            source,
        }
    })?;
    Ok(token)
}

/// Token nuevo con 16 bytes aleatorios del sistema, en hexadecimal minúscula.
fn generate() -> OverlayToken {
    let mut bytes = [0u8; TOKEN_BYTES];
    rand::fill(&mut bytes);
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    OverlayToken::new(hex).expect("16 bytes en hexadecimal son 32 caracteres válidos")
}

/// Escribe `content` en un temporal de la misma carpeta, con permisos privados desde el primer byte, y
/// lo renombra sobre `path`.
fn write_private_atomic(path: &Path, content: &str) -> io::Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(dir)?;
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let result = write_private(&temp, content).and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

fn write_private(path: &Path, content: &str) -> io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file: File = options.open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    file.write_all(content.as_bytes())?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicU32, Ordering},
    };

    /// Raíz temporal única que se borra al soltarla.
    struct TempRoot(PathBuf);

    impl TempRoot {
        fn new() -> Self {
            static COUNTER: AtomicU32 = AtomicU32::new(0);
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            Self(std::env::temp_dir().join(format!("syon-token-{}-{n}", std::process::id())))
        }

        fn paths(&self) -> AppPaths {
            AppPaths::under(&self.0)
        }
    }

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn token_is_128_bits_and_redacted_in_debug() {
        let root = TempRoot::new();
        let paths = root.paths();
        let token = load_or_create(&paths, false).unwrap();

        let secret = token.expose_secret();
        assert_eq!(secret.len(), 32);
        assert!(
            secret
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        );
        assert!(!format!("{token:?}").contains(secret));
        // El archivo está en la carpeta de datos y solo contiene el token.
        assert_eq!(
            paths.overlay_token_file(),
            paths.data_dir().join("overlay-token")
        );
        assert_eq!(
            fs::read_to_string(paths.overlay_token_file()).unwrap(),
            secret
        );
        // No quedan temporales.
        assert_eq!(fs::read_dir(paths.data_dir()).unwrap().count(), 1);
    }

    #[test]
    fn existing_token_is_reused() {
        let root = TempRoot::new();
        let paths = root.paths();
        let first = load_or_create(&paths, false).unwrap();
        let second = load_or_create(&paths, false).unwrap();
        assert_eq!(first, second);

        // Un salto de línea final (por editar el archivo a mano) no invalida el token.
        fs::write(
            paths.overlay_token_file(),
            format!("{}\n", first.expose_secret()),
        )
        .unwrap();
        assert_eq!(load_or_create(&paths, false).unwrap(), first);
    }

    #[test]
    fn regeneration_replaces_token() {
        let root = TempRoot::new();
        let paths = root.paths();
        let old = load_or_create(&paths, false).unwrap();
        let new = load_or_create(&paths, true).unwrap();

        assert_ne!(old, new);
        assert_eq!(
            fs::read_to_string(paths.overlay_token_file()).unwrap(),
            new.expose_secret()
        );
        assert_eq!(load_or_create(&paths, false).unwrap(), new);
    }

    #[test]
    fn an_invalid_token_file_is_replaced_without_failing() {
        let root = TempRoot::new();
        let paths = root.paths();
        fs::create_dir_all(paths.data_dir()).unwrap();
        for content in ["", "corto", "ABCDEF0123456789ABCDEF0123456789"] {
            fs::write(paths.overlay_token_file(), content).unwrap();
            let token = load_or_create(&paths, false).unwrap();
            assert_eq!(token.expose_secret().len(), 32);
            assert_ne!(token.expose_secret(), content);
        }
    }

    #[test]
    fn a_data_dir_that_is_not_a_directory_is_an_error_that_names_the_token_but_never_shows_it() {
        let root = TempRoot::new();
        let paths = root.paths();
        // `data` es un archivo: ni se puede leer ni crear el token.
        fs::create_dir_all(&root.0).unwrap();
        fs::write(paths.data_dir(), "no soy una carpeta").unwrap();
        for regenerate in [false, true] {
            let error = load_or_create(&paths, regenerate).unwrap_err();
            let text = error.to_string();
            assert!(text.starts_with("no se pudo "), "{text}");
            assert!(text.contains("el token del overlay"), "{text}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn unix_token_mode_is_0600() {
        use std::os::unix::fs::PermissionsExt;
        let root = TempRoot::new();
        let paths = root.paths();
        load_or_create(&paths, false).unwrap();
        let mode = fs::metadata(paths.overlay_token_file())
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        load_or_create(&paths, true).unwrap();
        let mode = fs::metadata(paths.overlay_token_file())
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
