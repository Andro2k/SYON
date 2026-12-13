//! Puerto de la búsqueda de GIF para el comando `!gif`
//! ([diseño 017](../../../docs/designs/017-gifs-de-giphy-en-el-chat.md)).

use crate::MinimumChatRole;
use std::{error::Error, fmt, future::Future, path::PathBuf, pin::Pin};

/// Clasificación máxima del contenido que se pide a GIPHY.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GifRating {
    /// Apto para todo público.
    #[default]
    G,
    /// Puede requerir orientación de un adulto.
    Pg,
    /// No recomendado para menores de 13 años.
    Pg13,
}

impl GifRating {
    /// Valor que entiende la API.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::G => "g",
            Self::Pg => "pg",
            Self::Pg13 => "pg-13",
        }
    }
}

/// Lo que hace falta para usar `!gif`. La clave es un secreto: `Debug` no la muestra.
#[derive(Clone, PartialEq, Eq)]
pub struct GifConfig {
    /// Clave de la API de GIPHY.
    pub api_key: String,
    /// Clasificación máxima.
    pub rating: GifRating,
    /// Rol mínimo para usar el comando.
    pub minimum_role: MinimumChatRole,
}

impl fmt::Debug for GifConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GifConfig")
            .field("api_key", &"<oculta>")
            .field("rating", &self.rating)
            .field("minimum_role", &self.minimum_role)
            .finish()
    }
}

/// Por qué no se pudo obtener un GIF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GifError {
    /// La búsqueda no encontró nada.
    NoResults,
    /// No hubo respuesta.
    Unreachable(String),
    /// El servidor contestó con un estado que no es de éxito (429: cuota agotada).
    Rejected(u16),
    /// La respuesta o la imagen no sirven.
    Unusable,
    /// No se pudo guardar en la caché.
    Storage(String),
}

impl fmt::Display for GifError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoResults => write!(f, "no hay resultados"),
            Self::Unreachable(reason) => write!(f, "no se pudo conectar con GIPHY: {reason}"),
            Self::Rejected(status) => write!(f, "GIPHY contestó {status}"),
            Self::Unusable => write!(f, "la respuesta de GIPHY no sirve"),
            Self::Storage(reason) => write!(f, "no se pudo guardar el GIF: {reason}"),
        }
    }
}

impl Error for GifError {}

/// Futuro de [`GifSearch::fetch`]: la ruta del archivo del GIF.
pub type GifFuture<'a> = Pin<Box<dyn Future<Output = Result<PathBuf, GifError>> + Send + 'a>>;

/// Busca un GIF y lo deja como archivo local.
pub trait GifSearch: Send + Sync {
    /// Ruta del primer GIF que responde a `query`.
    fn fetch<'a>(&'a self, query: &'a str) -> GifFuture<'a>;
}
