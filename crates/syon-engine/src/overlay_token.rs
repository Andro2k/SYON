use crate::AppPaths;
use std::{error::Error, fmt, io};
use syon_app::{CredentialError, OverlayToken};
use syon_storage_credentials::TomlCredentialStore;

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

/// Lee el token de los overlays o crea uno nuevo. Vive en la sección `[overlay]` de `credentials.toml`.
///
/// Con `regenerate` a `false` reutiliza el token guardado; si no hay o no es un token válido, crea otro.
/// Con `regenerate` a `true` lo reemplaza siempre, lo que invalida las URL que ya estén pegadas en OBS.
/// Son 128 bits aleatorios en 32 caracteres hexadecimales.
pub fn load_or_create(
    paths: &AppPaths,
    regenerate: bool,
) -> Result<OverlayToken, OverlayTokenFileError> {
    let store = TomlCredentialStore::new(paths.credentials_file());
    if !regenerate && let Some(text) = store.overlay_token().map_err(failure("leer"))? {
        match OverlayToken::new(text) {
            Ok(token) => return Ok(token),
            Err(_) => log::warn!("overlay: el token guardado no es válido; se crea uno nuevo"),
        }
    }
    let token = generate();
    store
        .save_overlay_token(token.expose_secret())
        .map_err(failure("guardar"))?;
    Ok(token)
}

fn failure(action: &'static str) -> impl FnOnce(CredentialError) -> OverlayTokenFileError {
    move |error| OverlayTokenFileError::Io {
        action,
        source: io::Error::other(error.to_string()),
    }
}

/// Token nuevo con 16 bytes aleatorios del sistema, en hexadecimal minúscula.
fn generate() -> OverlayToken {
    let mut bytes = [0u8; TOKEN_BYTES];
    rand::fill(&mut bytes);
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    OverlayToken::new(hex).expect("16 bytes en hexadecimal son 32 caracteres válidos")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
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

    fn stored(paths: &AppPaths) -> String {
        TomlCredentialStore::new(paths.credentials_file())
            .overlay_token()
            .unwrap()
            .unwrap()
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
        assert_eq!(stored(&paths), secret);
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
    }

    #[test]
    fn regeneration_replaces_token() {
        let root = TempRoot::new();
        let paths = root.paths();
        let old = load_or_create(&paths, false).unwrap();
        let new = load_or_create(&paths, true).unwrap();

        assert_ne!(old, new);
        assert_eq!(stored(&paths), new.expose_secret());
        assert_eq!(load_or_create(&paths, false).unwrap(), new);
    }

    #[test]
    fn an_invalid_stored_token_is_replaced_without_failing() {
        let root = TempRoot::new();
        let paths = root.paths();
        for content in ["", "corto", "ABCDEF0123456789ABCDEF0123456789"] {
            TomlCredentialStore::new(paths.credentials_file())
                .save_overlay_token(content)
                .unwrap();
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
        let mode = fs::metadata(paths.credentials_file())
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        load_or_create(&paths, true).unwrap();
        let mode = fs::metadata(paths.credentials_file())
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
