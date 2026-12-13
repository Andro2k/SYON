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
    /// El GIF del enlace supera la clasificación permitida.
    NotAllowed,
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
            Self::NotAllowed => write!(f, "el GIF supera la clasificación permitida"),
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

/// Identificador del GIF si `text` entero es un enlace a un GIF o sticker de GIPHY. Los enlaces a otros sitios y los
/// acortados (`gph.is`) no se reconocen.
#[must_use]
pub fn giphy_link_id(text: &str) -> Option<&str> {
    if text.contains(char::is_whitespace) {
        return None;
    }
    let rest = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"))
        .unwrap_or(text);
    let rest = rest.split(['?', '#']).next()?;
    let (host, path) = rest.split_once('/')?;
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let id = match (host, parts.as_slice()) {
        ("giphy.com" | "www.giphy.com", ["gifs" | "stickers", slug]) => slug.rsplit('-').next()?,
        ("i.giphy.com", [file]) => file.split('.').next()?,
        (host, ["media", .., id, _file])
            if (host == "i.giphy.com" || host.starts_with("media"))
                && host.ends_with(".giphy.com") =>
        {
            id
        }
        _ => return None,
    };
    let valid = !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric());
    valid.then_some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saca_el_identificador_de_las_formas_de_enlace_de_giphy() {
        for link in [
            "https://giphy.com/gifs/gato-baila-abc123",
            "https://media2.giphy.com/media/v1.Y2lkPTc5/abc123/giphy.gif?cid=1",
            "https://i.giphy.com/abc123.gif",
            "giphy.com/gifs/abc123",
        ] {
            assert_eq!(giphy_link_id(link), Some("abc123"), "{link}");
        }
    }

    #[test]
    fn otros_sitios_y_texto_suelto_no_son_enlaces() {
        for text in [
            "gato",
            "https://tenor.com/view/abc123",
            "https://giphy.com.evil.test/gifs/abc123",
            "mira https://giphy.com/gifs/abc123",
        ] {
            assert_eq!(giphy_link_id(text), None, "{text}");
        }
    }
}
