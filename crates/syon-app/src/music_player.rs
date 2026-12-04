use std::{error::Error, fmt, future::Future, pin::Pin, sync::Arc, time::Duration};

/// El audio de una pista, entero y en memoria. Clonarlo no copia los bytes, así que la pista que
/// espera su turno y la que suena pueden compartirlo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackAudio {
    bytes: Arc<[u8]>,
}

impl TrackAudio {
    /// Envuelve los bytes de un archivo de audio ya descargado.
    pub fn new(bytes: Vec<u8>) -> Self {
        Self {
            bytes: bytes.into(),
        }
    }

    /// Los bytes, tal como llegaron.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Una referencia compartida a los bytes, para decodificarlos en otro hilo sin copiarlos.
    pub fn shared_bytes(&self) -> Arc<[u8]> {
        Arc::clone(&self.bytes)
    }

    /// Tamaño en bytes.
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Verdadero si no hay ningún byte.
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }
}

/// Motivo por el que no suena una pista.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MusicPlayerError {
    /// No hay dispositivo de salida de audio.
    NoDevice,
    /// Los bytes no se pudieron decodificar: no son un audio que el reproductor entienda.
    Decode,
    /// Otro fallo de reproducción, con un texto propio y sin datos de la pista.
    Failed(String),
}

impl fmt::Display for MusicPlayerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDevice => f.write_str("no hay dispositivo de salida de audio"),
            Self::Decode => f.write_str("no se pudo decodificar el audio de la pista"),
            Self::Failed(detail) => write!(f, "no se pudo reproducir la pista: {detail}"),
        }
    }
}

impl Error for MusicPlayerError {}

/// Futuro de una pista que suena: se resuelve cuando termina por sí sola, y si se suelta antes, la
/// pista se corta.
pub type MusicPlayFuture<'a> =
    Pin<Box<dyn Future<Output = Result<(), MusicPlayerError>> + Send + 'a>>;

/// Volumen máximo de [`MusicPlayer`], en porcentaje.
pub const MAX_VOLUME: u8 = 100;

/// Puerto de reproducción de música: una pista a la vez, con pausa y volumen. Los métodos de control
/// actúan sobre la pista que suena y no hacen nada si no suena ninguna.
pub trait MusicPlayer: Send + Sync {
    /// Suena la pista con ese volumen, de 0 a [`MAX_VOLUME`] (un valor mayor se lleva al máximo), y
    /// vuelve cuando termina. Soltar el futuro la corta. Empezar otra pista mientras suena una es
    /// un error de quien llama, no algo que el reproductor arregle.
    fn play<'a>(&'a self, audio: &'a TrackAudio, volume: u8) -> MusicPlayFuture<'a>;

    /// Pausa la pista que suena.
    fn pause(&self);

    /// Reanuda la pista en pausa.
    fn resume(&self);

    /// Cambia el volumen de la pista que suena, de 0 a [`MAX_VOLUME`].
    fn set_volume(&self, volume: u8);

    /// Por dónde va la pista que suena, o `None` si no suena ninguna. En pausa se queda quieto.
    fn position(&self) -> Option<Duration>;

    /// Verdadero si hay una pista que suena y está en pausa.
    fn is_paused(&self) -> bool;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_audio_conserva_sus_bytes_y_clonarlo_no_los_copia() {
        let audio = TrackAudio::new(vec![1, 2, 3]);
        assert_eq!(audio.as_bytes(), [1, 2, 3]);
        assert_eq!(audio.len(), 3);
        assert!(!audio.is_empty());
        let copia = audio.clone();
        assert!(Arc::ptr_eq(&audio.shared_bytes(), &copia.shared_bytes()));
        assert_eq!(copia, audio);
    }

    #[test]
    fn un_audio_sin_bytes_esta_vacio() {
        assert!(TrackAudio::new(Vec::new()).is_empty());
    }

    #[test]
    fn los_errores_se_leen_en_espanol_y_no_traen_datos_de_la_pista() {
        assert!(
            MusicPlayerError::NoDevice
                .to_string()
                .contains("dispositivo")
        );
        assert!(MusicPlayerError::Decode.to_string().contains("decodificar"));
        assert_eq!(
            MusicPlayerError::Failed("x".into()).to_string(),
            "no se pudo reproducir la pista: x"
        );
    }
}
