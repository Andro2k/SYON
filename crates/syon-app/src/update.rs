//! Actualizaciones (ADR-0050): la última versión publicada y si es más nueva que la que corre.

use std::{
    error::Error,
    fmt,
    future::Future,
    path::{Path, PathBuf},
    pin::Pin,
};

/// Versión `mayor.menor.parche`. El orden de los campos da el orden entre versiones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    major: u32,
    minor: u32,
    patch: u32,
}

impl Version {
    /// Lee `0.10.0` o la etiqueta `v0.10.0`; cualquier otra forma es `None`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
        let mut next = || -> Option<u32> { parts.next()?.parse().ok() };
        let version = Self {
            major: next()?,
            minor: next()?,
            patch: next()?,
        };
        parts.next().is_none().then_some(version)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Una versión publicada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// Su número.
    pub version: Version,
    /// La página desde la que se descarga.
    pub page: String,
    /// Las notas de la versión, en Markdown; vacías si no las tiene.
    pub notes: String,
}

/// Resultado de buscar actualizaciones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateStatus {
    /// No hay ninguna más nueva.
    UpToDate,
    /// Hay una más nueva.
    Available(Release),
    /// Todavía no se ha publicado ninguna versión.
    NoReleases,
}

impl UpdateStatus {
    /// Compara la versión que corre con la última publicada.
    #[must_use]
    pub fn of(current: Version, latest: Option<Release>) -> Self {
        match latest {
            None => Self::NoReleases,
            Some(release) if release.version > current => Self::Available(release),
            Some(_) => Self::UpToDate,
        }
    }
}

/// Por qué no se pudo saber cuál es la última versión.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateError {
    /// Sin red o sin respuesta.
    Unreachable(String),
    /// El servidor contestó con un error.
    Rejected(u16),
    /// La respuesta no tiene la forma esperada.
    Unusable,
}

impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreachable(reason) => write!(f, "no se pudo conectar con GitHub: {reason}"),
            Self::Rejected(status) => write!(f, "GitHub contestó {status}"),
            Self::Unusable => write!(f, "la respuesta de GitHub no sirve"),
        }
    }
}

impl Error for UpdateError {}

/// Futuro de [`UpdateSource::latest`].
pub type UpdateFuture<'a> =
    Pin<Box<dyn Future<Output = Result<Option<Release>, UpdateError>> + Send + 'a>>;

/// Futuro de [`UpdateSource::notes`].
pub type NotesFuture<'a> =
    Pin<Box<dyn Future<Output = Result<Option<String>, UpdateError>> + Send + 'a>>;

/// Dónde se publican las versiones de SYON.
pub trait UpdateSource: Send + Sync {
    /// La última versión publicada, o `None` si no hay ninguna.
    fn latest(&self) -> UpdateFuture<'_>;

    /// Las notas, en Markdown, de la versión `version`; `None` si no hay un release con ese número.
    fn notes(&self, version: Version) -> NotesFuture<'_>;
}

/// Por qué no se obtuvo un instalador fiable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadError {
    /// No se pudo bajar algún archivo.
    Fetch(UpdateError),
    /// La firma o la huella no coinciden: no se ejecuta nada.
    Untrusted(&'static str),
    /// No se pudo guardar en disco.
    Io(String),
}

impl fmt::Display for DownloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Fetch(error) => write!(f, "no se pudo descargar la actualización: {error}"),
            Self::Untrusted(reason) => write!(f, "la descarga no es de fiar: {reason}"),
            Self::Io(reason) => write!(f, "no se pudo guardar la actualización: {reason}"),
        }
    }
}

impl Error for DownloadError {}

/// Futuro de [`UpdateDownloader::download`].
pub type DownloadFuture<'a> =
    Pin<Box<dyn Future<Output = Result<PathBuf, DownloadError>> + Send + 'a>>;

/// Baja el instalador de una versión y solo lo entrega si su firma es válida.
pub trait UpdateDownloader: Send + Sync {
    /// Guarda en `dir` el instalador de `version` y devuelve su ruta.
    fn download<'a>(&'a self, version: Version, dir: &'a Path) -> DownloadFuture<'a>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(version: &str) -> Release {
        Release {
            version: Version::parse(version).unwrap(),
            page: String::new(),
            notes: String::new(),
        }
    }

    #[test]
    fn lee_etiquetas_y_rechaza_otras_formas() {
        assert_eq!(Version::parse("v0.10.0"), Version::parse("0.10.0"));
        for text in ["", "v1", "1.2", "1.2.3.4", "1.2.x", "modelo-voz-1"] {
            assert_eq!(Version::parse(text), None, "{text}");
        }
    }

    #[test]
    fn compara_por_numero_y_no_por_texto() {
        let current = Version::parse("0.9.0").unwrap();
        assert!(matches!(
            UpdateStatus::of(current, Some(release("0.10.0"))),
            UpdateStatus::Available(_)
        ));
        assert_eq!(
            UpdateStatus::of(current, Some(release("0.9.0"))),
            UpdateStatus::UpToDate
        );
        assert_eq!(UpdateStatus::of(current, None), UpdateStatus::NoReleases);
    }
}
