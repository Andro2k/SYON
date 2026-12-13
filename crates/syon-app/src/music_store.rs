use std::{error::Error, fmt};

use syon_domain::Timestamp;

use crate::music::{HistoryEntry, QueueEntry, Track};

/// Caracteres máximos del nombre de una playlist.
pub const MAX_PLAYLIST_NAME_CHARS: usize = 50;

/// Pistas máximas de una playlist.
pub const MAX_PLAYLIST_TRACKS: usize = 500;

/// Motivo por el que un texto no sirve como nombre de playlist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaylistNameError {
    /// No quedó nada tras recortar los espacios.
    Empty,
    /// Supera [`MAX_PLAYLIST_NAME_CHARS`] caracteres.
    TooLong {
        /// Máximo de caracteres admitido.
        max: usize,
    },
    /// Lleva caracteres de control, saltos de línea incluidos.
    InvalidCharacters,
}

impl fmt::Display for PlaylistNameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("el nombre de la playlist está vacío"),
            Self::TooLong { max } => {
                write!(f, "el nombre de la playlist supera los {max} caracteres")
            }
            Self::InvalidCharacters => {
                f.write_str("el nombre de la playlist lleva caracteres no válidos")
            }
        }
    }
}

impl Error for PlaylistNameError {}

/// Una playlist: un nombre y una lista ordenada de pistas, solo con sus datos. Dos nombres que solo
/// se distinguen por las mayúsculas son la misma playlist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Playlist {
    name: String,
    /// Las pistas, por orden. Como mucho [`MAX_PLAYLIST_TRACKS`]: el almacén rechaza más.
    pub tracks: Vec<Track>,
}

impl Playlist {
    /// Crea una playlist vacía con ese nombre, sin los espacios de los extremos.
    pub fn new(name: &str) -> Result<Self, PlaylistNameError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(PlaylistNameError::Empty);
        }
        if name.chars().any(char::is_control) {
            return Err(PlaylistNameError::InvalidCharacters);
        }
        if name.chars().count() > MAX_PLAYLIST_NAME_CHARS {
            return Err(PlaylistNameError::TooLong {
                max: MAX_PLAYLIST_NAME_CHARS,
            });
        }
        Ok(Self {
            name: name.to_owned(),
            tracks: Vec::new(),
        })
    }

    /// El nombre, tal como se escribió al crearla.
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// Una playlist en un listado: su nombre y cuántas pistas tiene.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistSummary {
    /// Nombre de la playlist.
    pub name: String,
    /// Número de pistas.
    pub tracks: usize,
}

/// Lo que sobrevive a un reinicio de la cola: el volumen que dejó el streamer y las pistas que
/// quedaban, con la que sonaba la primera.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MusicState {
    /// Volumen guardado, de 0 a 100; `None` si nunca se cambió y vale el de los ajustes.
    pub volume: Option<u8>,
    /// Pistas pendientes, por orden.
    pub queue: Vec<QueueEntry>,
}

/// No se pudo leer o guardar lo de la música.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MusicStoreError {
    /// Fallo del almacén, sin rutas ni datos de la música.
    Store(String),
}

impl fmt::Display for MusicStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Store(detail) => {
                write!(f, "no se pudo acceder a los datos de la música: {detail}")
            }
        }
    }
}

impl Error for MusicStoreError {}

/// Una pista del historial con las veces que sonó.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopTrack {
    /// La pista.
    pub track: Track,
    /// Cuántas veces sonó o se saltó (las que fallaron no cuentan).
    pub plays: u32,
}

/// Puerto de almacenamiento de la música: la cola y el volumen entre arranques, el historial, las
/// playlists y las búsquedas ya resueltas. Solo guarda datos de pistas, nunca audio. Un fallo se
/// devuelve siempre: no hay copia en memoria que haga pasar por guardado lo que no lo está.
pub trait MusicStore: Send + Sync {
    /// Lee el volumen y la cola guardados; vacíos si no hay nada.
    fn load_state(&self) -> Result<MusicState, MusicStoreError>;

    /// Guarda el estado completo, sustituyendo al anterior de forma atómica.
    fn save_state(&self, state: &MusicState) -> Result<(), MusicStoreError>;

    /// Añade una pista al historial. El almacén conserva solo las más recientes.
    fn record_history(&self, entry: &HistoryEntry) -> Result<(), MusicStoreError>;

    /// Las últimas pistas del historial, de la más nueva a la más antigua.
    fn recent_history(&self, limit: usize) -> Result<Vec<HistoryEntry>, MusicStoreError>;

    /// Las pistas que más veces sonaron en el historial (sin contar las que fallaron), de más a menos y, a igualdad, la
    /// más reciente primero, con sus datos de la última vez que sonaron. Por defecto no hay ranking.
    fn top_tracks(&self, _limit: usize) -> Result<Vec<TopTrack>, MusicStoreError> {
        Ok(Vec::new())
    }

    /// Las playlists guardadas, por nombre.
    fn list_playlists(&self) -> Result<Vec<PlaylistSummary>, MusicStoreError>;

    /// La playlist con ese nombre, sin distinguir mayúsculas; `None` si no existe.
    fn load_playlist(&self, name: &str) -> Result<Option<Playlist>, MusicStoreError>;

    /// Guarda la playlist entera, creándola o sustituyendo a la que tuviera ese nombre. Rechaza las
    /// que superan [`MAX_PLAYLIST_TRACKS`] pistas.
    fn save_playlist(&self, playlist: &Playlist) -> Result<(), MusicStoreError>;

    /// Borra la playlist con ese nombre y dice si existía.
    fn delete_playlist(&self, name: &str) -> Result<bool, MusicStoreError>;

    /// La pista que devolvió esa búsqueda si se guardó en `newer_than` o después. La búsqueda es el
    /// texto de `MusicQuery::Search`, sin distinguir mayúsculas.
    fn cached_search(
        &self,
        query: &str,
        newer_than: Timestamp,
    ) -> Result<Option<Track>, MusicStoreError>;

    /// Guarda la pista que devolvió una búsqueda. El almacén conserva solo las más recientes.
    fn cache_search(
        &self,
        query: &str,
        track: &Track,
        now: Timestamp,
    ) -> Result<(), MusicStoreError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_nombre_se_recorta_y_se_conserva_como_se_escribio() {
        assert_eq!(
            Playlist::new("  Rock Clásico ").unwrap().name(),
            "Rock Clásico"
        );
    }

    #[test]
    fn un_nombre_vacio_largo_o_con_control_se_rechaza() {
        assert_eq!(Playlist::new("   "), Err(PlaylistNameError::Empty));
        assert_eq!(
            Playlist::new("a\nb"),
            Err(PlaylistNameError::InvalidCharacters)
        );
        assert_eq!(
            Playlist::new("a\u{0}b"),
            Err(PlaylistNameError::InvalidCharacters)
        );
        let justo = "a".repeat(MAX_PLAYLIST_NAME_CHARS);
        assert!(Playlist::new(&justo).is_ok());
        assert_eq!(
            Playlist::new(&"a".repeat(MAX_PLAYLIST_NAME_CHARS + 1)),
            Err(PlaylistNameError::TooLong {
                max: MAX_PLAYLIST_NAME_CHARS
            })
        );
        // Se cuentan caracteres, no bytes.
        assert!(Playlist::new(&"é".repeat(MAX_PLAYLIST_NAME_CHARS)).is_ok());
    }

    #[test]
    fn una_playlist_nueva_esta_vacia() {
        assert!(Playlist::new("a").unwrap().tracks.is_empty());
    }

    #[test]
    fn el_estado_por_defecto_no_tiene_volumen_ni_cola() {
        let state = MusicState::default();
        assert_eq!(state.volume, None);
        assert!(state.queue.is_empty());
    }
}
