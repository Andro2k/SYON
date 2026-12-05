use std::{error::Error, fmt, future::Future, pin::Pin};

use crate::{
    music::{Track, VideoId},
    music_player::TrackAudio,
};

/// Motivo por el que una fuente de música no entrega una pista. Los textos no llevan la consulta
/// de quien pidió ni direcciones: solo dicen qué falló.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackSourceError {
    /// La búsqueda no devolvió nada o el vídeo no existe o no se puede ver.
    NotFound,
    /// El servicio no sirve el audio de esa pista: es un directo, tiene restricción de edad o de
    /// región, o el servicio cambió y el cliente ya no sabe pedirlo.
    Unavailable(String),
    /// El audio supera el máximo de bytes que se permite leer.
    TooLarge {
        /// Máximo de bytes admitido.
        max_bytes: u64,
    },
    /// Falló la red o el servicio no respondió a tiempo.
    Network(String),
    /// La respuesta del servicio no tiene la forma esperada.
    Unreadable(String),
}

impl fmt::Display for TrackSourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => f.write_str("no se encontró la pista"),
            Self::Unavailable(detail) => {
                write!(f, "el audio de la pista no está disponible: {detail}")
            }
            Self::TooLarge { max_bytes } => write!(
                f,
                "el audio de la pista supera el máximo de {} MB",
                max_bytes / (1024 * 1024)
            ),
            Self::Network(detail) => write!(f, "fallo de red al pedir la pista: {detail}"),
            Self::Unreadable(detail) => {
                write!(f, "respuesta ilegible al pedir la pista: {detail}")
            }
        }
    }
}

impl Error for TrackSourceError {}

/// Futuro de una operación de [`TrackSource`].
pub type TrackSourceFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, TrackSourceError>> + Send + 'a>>;

/// Puerto de la fuente de música: de un texto o un identificador a la pista y a su audio.
///
/// Son tres métodos porque ocurren en momentos distintos: `search` y `lookup` al pedirse la
/// pista, para poder contestar con su título sin tocar el audio, y `open` al tocarla o antes, al
/// precargar la siguiente. El audio vive solo en memoria, nunca en disco (diseño 011, sección 10).
pub trait TrackSource: Send + Sync {
    /// Busca una pista por texto y devuelve la primera que tenga duración conocida.
    fn search<'a>(&'a self, query: &'a str) -> TrackSourceFuture<'a, Track>;

    /// Consulta los datos de un vídeo por su identificador.
    fn lookup<'a>(&'a self, id: &'a VideoId) -> TrackSourceFuture<'a, Track>;

    /// Lee el audio entero de la pista. Falla con [`TrackSourceError::TooLarge`] sin leerlo si su
    /// tamaño anunciado supera `max_bytes`, y también si lo supera al leerlo.
    fn open<'a>(&'a self, track: &'a Track, max_bytes: u64) -> TrackSourceFuture<'a, TrackAudio>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_errores_se_leen_en_espanol() {
        assert!(
            TrackSourceError::NotFound
                .to_string()
                .contains("no se encontró")
        );
        assert_eq!(
            TrackSourceError::TooLarge {
                max_bytes: 48 * 1024 * 1024
            }
            .to_string(),
            "el audio de la pista supera el máximo de 48 MB"
        );
        assert!(
            TrackSourceError::Unavailable("directo".into())
                .to_string()
                .ends_with("directo")
        );
    }
}
