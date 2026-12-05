use crate::{
    store::{WRITE_LOCK, write_atomic},
    webhooks_format,
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::PoisonError,
};
use syon_app::{WebhookEndpoint, WebhookEndpointStore, WebhookStoreError, validate_endpoints};

/// Guarda los destinos de webhooks en un archivo TOML cuya ruta recibe por constructor: este tipo
/// no consulta el sistema operativo para ubicarla. Contiene direcciones y secretos, así que en
/// Unix el archivo queda legible solo por su dueño y, como `credentials.toml`, está en claro.
#[derive(Debug, Clone)]
pub struct TomlWebhookStore {
    path: PathBuf,
}

impl TomlWebhookStore {
    /// Crea el adaptador para el archivo `path`. No toca el disco hasta `load` o `save`.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Ruta del archivo de destinos.
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn io_error(&self, source: io::Error) -> WebhookStoreError {
        WebhookStoreError::Io {
            path: self.path.clone(),
            source,
        }
    }

    fn invalid(&self, detail: impl ToString) -> WebhookStoreError {
        WebhookStoreError::Invalid {
            path: self.path.clone(),
            detail: detail.to_string(),
        }
    }
}

impl WebhookEndpointStore for TomlWebhookStore {
    fn load(&self) -> Result<Vec<WebhookEndpoint>, WebhookStoreError> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(self.io_error(error)),
        };
        let text = String::from_utf8(bytes)
            .map_err(|_| self.invalid("el archivo no es texto UTF-8 válido"))?;
        webhooks_format::parse(&text).map_err(|detail| self.invalid(detail))
    }

    /// Escribe la lista completa de forma atómica. Una lista inválida no se escribe y un archivo
    /// existente pero ilegible tampoco se sobrescribe.
    fn save(&self, endpoints: &[WebhookEndpoint]) -> Result<(), WebhookStoreError> {
        validate_endpoints(endpoints).map_err(|error| self.invalid(error))?;
        let _guard = WRITE_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        if self.path.exists() {
            self.load()?;
        }
        let content = webhooks_format::render(endpoints).map_err(|error| self.invalid(error))?;
        write_atomic(&self.path, &content).map_err(|error| self.io_error(error))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        collections::BTreeSet,
        sync::atomic::{AtomicU32, Ordering},
    };
    use syon_app::{WebhookEventType, WebhookFormat, WebhookPlatform, WebhookSecret, WebhookUrl};

    /// Carpeta temporal única que se borra al soltarla (sin dependencias de prueba).
    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            static COUNTER: AtomicU32 = AtomicU32::new(0);
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir =
                std::env::temp_dir().join(format!("syon-webhooks-{}-{n}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn file(&self) -> PathBuf {
            self.0.join("webhooks.toml")
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn endpoint(id: &str, name: &str) -> WebhookEndpoint {
        WebhookEndpoint {
            id: id.to_owned(),
            name: name.to_owned(),
            url: WebhookUrl::parse("https://example.com/hook/TOKEN-SECRETO").unwrap(),
            format: WebhookFormat::Generic,
            events: BTreeSet::from([WebhookEventType::Reward]),
            platforms: BTreeSet::from([WebhookPlatform::Kick]),
            secret: Some(WebhookSecret::new("secreto-hmac").unwrap()),
            enabled: true,
        }
    }

    #[test]
    fn sin_archivo_la_lista_esta_vacia_y_no_se_escribe_nada() {
        let dir = TempDir::new();
        let store = TomlWebhookStore::new(dir.file());
        assert_eq!(store.load().unwrap(), Vec::new());
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 0);
    }

    #[test]
    fn guardar_y_cargar_devuelve_lo_mismo() {
        let dir = TempDir::new();
        let store = TomlWebhookStore::new(dir.file());
        let endpoints = vec![endpoint("e1", "Casa"), endpoint("e2", "Discord")];
        store.save(&endpoints).unwrap();
        assert_eq!(store.load().unwrap(), endpoints);
    }

    #[test]
    fn guardar_reemplaza_la_lista_y_no_deja_temporales() {
        let dir = TempDir::new();
        let store = TomlWebhookStore::new(dir.file());
        store
            .save(&[endpoint("e1", "Casa"), endpoint("e2", "Otro")])
            .unwrap();
        store.save(&[endpoint("e2", "Otro")]).unwrap();
        assert_eq!(store.load().unwrap(), vec![endpoint("e2", "Otro")]);
        store.save(&[]).unwrap();
        assert_eq!(store.load().unwrap(), Vec::new());
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    }

    #[test]
    fn save_crea_la_carpeta_si_no_existe() {
        let dir = TempDir::new();
        let path = dir.0.join("datos").join("syon").join("webhooks.toml");
        let store = TomlWebhookStore::new(&path);
        store.save(&[endpoint("e1", "Casa")]).unwrap();
        assert!(path.is_file());
    }

    #[test]
    fn una_lista_invalida_no_se_escribe() {
        let dir = TempDir::new();
        let store = TomlWebhookStore::new(dir.file());
        store.save(&[endpoint("e1", "Casa")]).unwrap();
        let before = fs::read_to_string(dir.file()).unwrap();

        let mut empty = endpoint("e2", "Sin eventos");
        empty.events.clear();
        let error = store.save(&[endpoint("e1", "Casa"), empty]).unwrap_err();
        assert!(matches!(error, WebhookStoreError::Invalid { .. }));
        assert!(error.to_string().contains("destino 2"), "{error}");
        assert!(
            store
                .save(&[endpoint("e1", "Casa"), endpoint("e1", "Otro")])
                .is_err()
        );
        assert!(
            store
                .save(&[endpoint("e1", "Casa"), endpoint("e2", "casa")])
                .is_err()
        );
        assert_eq!(fs::read_to_string(dir.file()).unwrap(), before);
    }

    #[test]
    fn un_archivo_invalido_es_un_error_y_nunca_se_sobrescribe() {
        let dir = TempDir::new();
        let text = "[[webhook]]\nid = \"a\"\nname = \"N\"\nurl = \"https://example.com/TOKEN-SECRETO\"\nevents = 7\n";
        fs::write(dir.file(), text).unwrap();
        let store = TomlWebhookStore::new(dir.file());

        let error = store.load().unwrap_err();
        assert!(matches!(error, WebhookStoreError::Invalid { .. }));
        assert!(!error.to_string().contains("TOKEN-SECRETO"), "{error}");
        assert!(store.save(&[endpoint("e1", "Casa")]).is_err());
        assert_eq!(fs::read_to_string(dir.file()).unwrap(), text);
    }

    #[test]
    fn un_archivo_que_no_es_utf8_es_invalido() {
        let dir = TempDir::new();
        fs::write(dir.file(), [0xff, 0xfe, 0x00]).unwrap();
        let store = TomlWebhookStore::new(dir.file());
        assert!(matches!(
            store.load(),
            Err(WebhookStoreError::Invalid { .. })
        ));
    }

    #[cfg(unix)]
    #[test]
    fn en_unix_el_archivo_solo_lo_lee_su_dueno() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new();
        let store = TomlWebhookStore::new(dir.file());
        store.save(&[endpoint("e1", "Casa")]).unwrap();
        let mode = fs::metadata(dir.file()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn varios_guardados_simultaneos_dejan_un_archivo_valido() {
        let dir = TempDir::new();
        let store = TomlWebhookStore::new(dir.file());
        std::thread::scope(|scope| {
            for n in 0..8 {
                let store = store.clone();
                scope.spawn(move || {
                    store
                        .save(&[endpoint(&format!("e{n}"), &format!("Destino {n}"))])
                        .unwrap();
                });
            }
        });
        assert_eq!(store.load().unwrap().len(), 1);
    }

    #[test]
    fn debug_no_imprime_nada_del_contenido() {
        let store = TomlWebhookStore::new("/tmp/webhooks.toml");
        assert!(format!("{store:?}").contains("webhooks.toml"));
    }
}
