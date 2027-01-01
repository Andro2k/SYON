use crate::store::{WRITE_LOCK, write_atomic};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf, sync::PoisonError};
use syon_app::{OBS_DEFAULT_PORT, ObsSettings};

/// Forma de `obs.toml`.
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct File {
    enabled: bool,
    port: u16,
    password: String,
}

impl Default for File {
    fn default() -> Self {
        Self {
            enabled: false,
            port: OBS_DEFAULT_PORT,
            password: String::new(),
        }
    }
}

/// Guarda la conexión con OBS en `obs.toml`, con los mismos permisos que las credenciales.
#[derive(Debug, Clone)]
pub struct TomlObsStore {
    path: PathBuf,
}

impl TomlObsStore {
    /// Crea el adaptador para `path`. No toca el disco hasta `load` o `save`.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Lo guardado; sin archivo, los valores por defecto.
    pub fn load(&self) -> io::Result<ObsSettings> {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(ObsSettings::default());
            }
            Err(error) => return Err(error),
        };
        // El error de `toml` cita la línea que falla, que puede ser la contraseña: no se propaga.
        let file: File = toml::from_str(&text)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "obs.toml no es válido"))?;
        Ok(ObsSettings {
            enabled: file.enabled,
            port: file.port,
            password: file.password,
        })
    }

    /// Escribe el archivo de forma atómica.
    pub fn save(&self, settings: &ObsSettings) -> io::Result<()> {
        let _guard = WRITE_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        let content = toml::to_string(&File {
            enabled: settings.enabled,
            port: settings.port,
            password: settings.password.clone(),
        })
        .map_err(io::Error::other)?;
        write_atomic(&self.path, &content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sin_archivo_esta_apagado_y_lo_guardado_se_recupera() {
        let dir = std::env::temp_dir().join(format!("syon-obs-{}", std::process::id()));
        let store = TomlObsStore::new(dir.join("obs.toml"));
        assert_eq!(store.load().unwrap(), ObsSettings::default());
        let settings = ObsSettings {
            enabled: true,
            port: 4460,
            password: "secreta".to_owned(),
        };
        store.save(&settings).unwrap();
        assert_eq!(store.load().unwrap(), settings);
        assert!(!format!("{settings:?}").contains("secreta"));
        let _ = fs::remove_dir_all(dir);
    }
}
