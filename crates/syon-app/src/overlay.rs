use crate::{
    OverlayAppearanceSettings, OverlayChatSettings, OverlayError, OverlayMusicSettings,
    RewardAlert, WidgetEvent,
};
use std::{error::Error, fmt, path::PathBuf};
use syon_domain::{ChatEmote, ChatRoles, Platform};

/// Longitud, en caracteres, del token de los overlays: 128 bits en hexadecimal.
const TOKEN_LENGTH: usize = 32;

/// Token que autoriza a una página de overlay a conectarse al servidor local.
///
/// Son exactamente 32 caracteres hexadecimales en minúscula. Es un secreto: `Debug` no lo muestra y
/// solo [`OverlayToken::expose_secret`] lo entrega, para quien debe compararlo o escribirlo en una URL.
#[derive(Clone, PartialEq, Eq)]
pub struct OverlayToken(String);

impl OverlayToken {
    /// Valida el texto del token.
    pub fn new(secret: String) -> Result<Self, OverlayTokenError> {
        let valid = secret.len() == TOKEN_LENGTH
            && secret
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        if valid {
            Ok(Self(secret))
        } else {
            Err(OverlayTokenError)
        }
    }

    /// El token en claro. Quien lo use no debe escribirlo en el registro.
    pub fn expose_secret(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for OverlayToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("OverlayToken(<oculto>)")
    }
}

/// El texto no es un token válido. No incluye el texto recibido, por si fuera un secreto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlayTokenError;

impl fmt::Display for OverlayTokenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "el token del overlay debe tener {TOKEN_LENGTH} caracteres hexadecimales en minúscula"
        )
    }
}

impl Error for OverlayTokenError {}

/// Línea de chat lista para el overlay: la plataforma, el autor y los emotes ya identificados.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayChatLine {
    /// Identificador del mensaje; la página lo usa para ponerle su GIF.
    pub message_id: String,
    /// Identificador del autor, para ponerle su avatar; vacío si no se conoce.
    pub author_id: String,
    /// Plataforma de origen, para su marca y el filtro `platforms`.
    pub platform: Platform,
    /// Nombre que se muestra.
    pub author: String,
    /// Color del nombre, si la plataforma lo indicó.
    pub color: Option<String>,
    /// Roles conocidos, que la página muestra como etiquetas de texto.
    pub roles: ChatRoles,
    /// Texto del mensaje.
    pub text: String,
    /// Emotes dentro del texto, con desplazamientos en bytes UTF-8.
    pub emotes: Vec<ChatEmote>,
    /// `true` si el mensaje es un comando; la página lo oculta salvo que se pida lo contrario.
    pub is_command: bool,
}

/// Lo que suena ahora, el contrato que F7 rellena y la página de música dibuja.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NowPlaying {
    /// Título de la pista.
    pub title: String,
    /// Artista.
    pub artist: String,
    /// Dirección de la miniatura, si la hay.
    pub thumbnail: Option<String>,
    /// Duración total en milisegundos.
    pub duration_ms: u64,
    /// Posición actual en milisegundos; la página avanza la barra con su propio reloj, salvo si
    /// `paused` es verdadero.
    pub position_ms: u64,
    /// La pista está en pausa: la barra se queda quieta en `position_ms`.
    pub paused: bool,
    /// Nombre visible de quien pidió la pista desde el chat; `None` si la puso el streamer.
    pub requester: Option<String>,
}

/// Lo que el engine manda a las pantallas. El adaptador decide cómo viaja.
#[derive(Debug, Clone, PartialEq)]
pub enum OverlayEvent {
    /// Una línea de chat.
    Chat(OverlayChatLine),
    /// Un canje de recompensa con su medio.
    Reward(RewardAlert),
    /// Lo que suena; `None` cuando no suena nada.
    Music(Option<NowPlaying>),
    /// Estado de un widget.
    Widget(WidgetEvent),
    /// Estilo y color de los widgets, que se aplican sin recargar la página.
    WidgetLook(OverlayAppearanceSettings),
    /// Ajustes de la música, que se aplican sin recargar la página.
    MusicConfig(OverlayMusicSettings),
    /// Ajustes del chat, que se aplican sin recargar la página.
    ChatConfig(OverlayChatSettings),
    /// El avatar de un autor, que llega después de su mensaje.
    ChatAvatar {
        /// Plataforma del autor.
        platform: Platform,
        /// Identificador del autor.
        author_id: String,
        /// Dirección de la imagen en el CDN de la plataforma.
        url: String,
    },
    /// Un mensaje borrado por la moderación: deja de mostrarse.
    ChatDeleted {
        /// Plataforma del mensaje.
        platform: Platform,
        /// Mensaje borrado.
        message_id: String,
    },
    /// Un usuario baneado o expulsado: dejan de mostrarse sus mensajes.
    ChatUserRemoved {
        /// Plataforma del usuario.
        platform: Platform,
        /// Nombre del usuario; los eventos de sanción no traen otro dato.
        name: String,
    },
    /// Una suscripción o un regalo de suscripciones, que el chat anuncia.
    ChatNotice {
        /// Plataforma del aviso.
        platform: Platform,
        /// Quien se suscribe o regala.
        user: String,
        /// `true` si es un regalo.
        gift: bool,
        /// Meses acumulados, o cantidad regalada.
        count: u32,
    },
    /// El GIF que pidió un mensaje con `!gif`.
    ChatGif {
        /// Mensaje que lo pidió.
        message_id: String,
        /// Archivo del GIF en la caché.
        path: PathBuf,
    },
}

/// Puerto de publicación hacia las pantallas de overlay (lo implementa el servidor de F6).
pub trait OverlayPublisher: Send + Sync {
    /// Manda el evento a las pantallas conectadas sin esperar a ninguna. Devuelve a cuántas llegó:
    /// cero (OBS cerrado) no es un error. Un error es que el servidor no pudo ni intentarlo.
    fn publish(&self, event: OverlayEvent) -> Result<usize, OverlayError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DeathCounter, WidgetEvent};
    use std::sync::Mutex;

    /// Publicador de prueba: recuerda lo publicado y devuelve un número de pantallas fijo.
    struct Recorder {
        screens: Result<usize, OverlayError>,
        seen: Mutex<Vec<OverlayEvent>>,
    }

    impl OverlayPublisher for Recorder {
        fn publish(&self, event: OverlayEvent) -> Result<usize, OverlayError> {
            self.seen.lock().unwrap().push(event);
            self.screens.clone()
        }
    }

    fn line() -> OverlayChatLine {
        OverlayChatLine {
            message_id: "m".to_owned(),
            author_id: "1".to_owned(),
            platform: Platform::Kick,
            author: "ana".to_owned(),
            color: None,
            roles: ChatRoles::default(),
            text: "hola".to_owned(),
            emotes: Vec::new(),
            is_command: false,
        }
    }

    #[test]
    fn overlay_events_compare_by_value() {
        let chat = OverlayEvent::Chat(line());
        assert_eq!(chat, OverlayEvent::Chat(line()));
        assert_ne!(
            chat,
            OverlayEvent::Chat(OverlayChatLine {
                is_command: true,
                ..line()
            })
        );
        assert_ne!(OverlayEvent::Music(None), chat);
        assert_eq!(
            OverlayEvent::Widget(WidgetEvent::DeathCounter(DeathCounter { count: 3 })),
            OverlayEvent::Widget(WidgetEvent::DeathCounter(DeathCounter { count: 3 }))
        );
    }

    #[test]
    fn now_playing_carries_the_f7_contract_and_an_empty_state() {
        let playing = NowPlaying {
            title: "Canción".to_owned(),
            artist: "Alguien".to_owned(),
            thumbnail: None,
            duration_ms: 180_000,
            position_ms: 1_500,
            paused: false,
            requester: Some("Ana".to_owned()),
        };
        assert_ne!(
            OverlayEvent::Music(Some(playing.clone())),
            OverlayEvent::Music(None)
        );
        assert_ne!(
            OverlayEvent::Music(Some(playing.clone())),
            OverlayEvent::Music(Some(NowPlaying {
                paused: true,
                ..playing.clone()
            })),
            "la pausa cambia el evento"
        );
        assert_eq!(playing.thumbnail, None);
    }

    #[test]
    fn publishing_to_zero_screens_is_not_an_error_but_an_unavailable_overlay_is() {
        let nobody = Recorder {
            screens: Ok(0),
            seen: Mutex::new(Vec::new()),
        };
        assert_eq!(nobody.publish(OverlayEvent::Music(None)), Ok(0));

        let two = Recorder {
            screens: Ok(2),
            seen: Mutex::new(Vec::new()),
        };
        assert_eq!(two.publish(OverlayEvent::Chat(line())), Ok(2));
        assert_eq!(two.seen.lock().unwrap().len(), 1);

        let down = Recorder {
            screens: Err(OverlayError::Unavailable),
            seen: Mutex::new(Vec::new()),
        };
        assert_eq!(
            down.publish(OverlayEvent::Music(None)),
            Err(OverlayError::Unavailable)
        );
    }

    #[test]
    fn the_publisher_can_be_used_as_a_shared_trait_object() {
        fn assert_send_sync<T: Send + Sync + ?Sized>() {}
        assert_send_sync::<dyn OverlayPublisher>();
    }

    #[test]
    fn a_token_is_exactly_32_lowercase_hex_characters() {
        let valid = "0123456789abcdef0123456789abcdef";
        assert_eq!(
            OverlayToken::new(valid.to_owned()).unwrap().expose_secret(),
            valid
        );

        for bad in [
            "",
            "0123456789abcdef0123456789abcde",   // 31
            "0123456789abcdef0123456789abcdef0", // 33
            "0123456789ABCDEF0123456789abcdef",  // mayúsculas
            "0123456789abcdeg0123456789abcdef",  // no hexadecimal
            "0123456789abcdef0123456789abcdé",   // carácter de dos bytes
        ] {
            assert_eq!(
                OverlayToken::new(bad.to_owned()),
                Err(OverlayTokenError),
                "{bad}"
            );
        }
    }

    #[test]
    fn the_token_never_appears_in_debug_or_in_its_error() {
        let secret = "0123456789abcdef0123456789abcdef";
        let token = OverlayToken::new(secret.to_owned()).unwrap();
        assert!(!format!("{token:?}").contains(secret));
        assert!(!format!("{token:?}").contains("0123"));
        assert!(!OverlayTokenError.to_string().contains("0123"));
    }
}
