//! Comandos que trae SYON. Su nombre y su respuesta son fijos; lo que se puede cambiar va en [`BuiltinRule`].

use crate::MinimumChatRole;
use syon_domain::Platform;

macro_rules! builtin_commands {
    ($($(#[$doc:meta])* $variant:ident => $key:literal),+ $(,)?) => {
        /// Un comando que trae SYON.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum BuiltinCommand {
            $($(#[$doc])* $variant),+
        }

        impl BuiltinCommand {
            /// Nombre estable con el que se guarda en los ajustes.
            #[must_use]
            pub const fn key(self) -> &'static str {
                match self {
                    $(Self::$variant => $key),+
                }
            }

            /// El comando que se guarda como `key`.
            #[must_use]
            pub fn from_key(key: &str) -> Option<Self> {
                match key {
                    $($key => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

builtin_commands! {
    /// Pedir una canción.
    Request => "request",
    /// Saltar la canción.
    Skip => "skip",
    /// Qué suena.
    Song => "song",
    /// Pausar la música.
    Pause => "pause",
    /// Reanudar la música.
    Resume => "resume",
    /// Puestos en la cola.
    Playlist => "playlist",
    /// Volumen.
    Volume => "volume",
    /// Saludo a otro canal.
    Shoutout => "shoutout",
    /// Combo de emotes de prueba.
    Combo => "combo",
    /// Contador de muertes.
    Deaths => "deaths",
    /// Marcador.
    Score => "score",
    /// Top de chatters.
    Chatters => "chatters",
    /// Temporizador.
    Timer => "timer",
    /// Cronómetro.
    Stopwatch => "stopwatch",
    /// Leer en alto.
    Tts => "tts",
    /// GIF de GIPHY.
    Gif => "gif",
}

/// Lo que el usuario cambió de un comando integrado. Sin regla, el comando usa sus valores de fábrica.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuiltinRule {
    /// Si responde.
    pub enabled: bool,
    /// Otros nombres con los que se invoca.
    pub aliases: Vec<String>,
    /// Roles que pueden usarlo; vacío, todos. El broadcaster siempre puede.
    pub allowed_roles: Vec<MinimumChatRole>,
    /// Plataformas donde responde; vacío, todas.
    pub platforms: Vec<Platform>,
    /// Espera por usuario, en segundos.
    pub cooldown_seconds: u64,
}
