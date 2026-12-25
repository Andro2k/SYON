//! Puerto de los controles multimedia del sistema operativo.

use crate::NowPlaying;

/// Lo que se pide desde los controles del sistema o las teclas multimedia.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaCommand {
    /// Seguir con la pista en pausa.
    Play,
    /// Pausar.
    Pause,
    /// Pasar a la siguiente.
    Next,
    /// Volver a la anterior.
    Previous,
}

/// Enseña al sistema operativo lo que suena. Sus fallos no cortan la música: cada adaptador los anota.
pub trait MediaSession: Send + Sync {
    /// Publica la pista actual, o `None` si no suena nada.
    fn update(&self, playing: Option<&NowPlaying>);
}
