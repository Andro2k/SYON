use crate::{Platform, Timestamp, User};

/// Identificador de un mensaje de chat, tal como lo entrega la plataforma. Un borrado
/// se refiere al mensaje por este valor. El adaptador garantiza que no esté vacío.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MessageId(String);

impl MessageId {
    /// Crea un identificador a partir del texto de la plataforma.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Texto del identificador.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Permisos conocidos del autor del mensaje en el canal de origen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChatRoles {
    /// El autor es quien transmite el canal.
    pub broadcaster: bool,
    /// El autor puede moderar el chat.
    pub moderator: bool,
    /// El autor es VIP.
    pub vip: bool,
    /// El autor está suscrito.
    pub subscriber: bool,
}

/// Un emote dentro del texto de un mensaje. Los desplazamientos son **bytes UTF-8** del texto original
/// del mensaje (no caracteres), de modo que `&text[start..end]` es el trozo que ocupa el emote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatEmote {
    /// Identificador del emote en la plataforma; con él se arma la URL de su imagen.
    pub id: String,
    /// Nombre que se muestra, por ejemplo `Kappa`.
    pub text: String,
    /// Primer byte del emote en el texto del mensaje.
    pub start: usize,
    /// Byte siguiente al último del emote (exclusivo).
    pub end: usize,
}

/// Mensaje escrito en el chat de una plataforma.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatMessage {
    /// Identificador del mensaje, usado por los borrados.
    pub id: MessageId,
    /// Quien lo escribió.
    pub author: User,
    /// Identificador estable del autor en la plataforma, si el evento lo incluye.
    pub author_id: Option<String>,
    /// Roles que la plataforma indicó para este autor.
    pub roles: ChatRoles,
    /// `Some(true)` si es la cuenta propia, `Some(false)` si es otra y `None` si se desconoce.
    pub is_self: Option<bool>,
    /// Texto del mensaje.
    pub text: String,
    /// Emotes que la plataforma indicó dentro del texto, ordenados por posición.
    pub emotes: Vec<ChatEmote>,
    /// Color del nombre del autor (`#rrggbb`), si la plataforma lo indica.
    pub color: Option<String>,
}

/// Una opción de una encuesta con los votos que lleva.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PollOption {
    /// Texto de la opción.
    pub label: String,
    /// Votos recibidos hasta ahora.
    pub votes: u64,
}

/// Estado de una encuesta del canal en un momento dado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PollSnapshot {
    /// Pregunta de la encuesta.
    pub title: String,
    /// Opciones con sus votos, en el orden de la plataforma.
    pub options: Vec<PollOption>,
    /// Duración total en segundos, si la plataforma la indica.
    pub duration_seconds: Option<u32>,
    /// Segundos que le quedan, si la plataforma lo indica.
    pub remaining_seconds: Option<u32>,
}

/// Mensaje que el canal tiene fijado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinnedMessage {
    /// Quien escribió el mensaje fijado.
    pub author: User,
    /// Texto del mensaje.
    pub text: String,
}

/// Algo que ocurrió en una plataforma, ya neutral a su formato original.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// Plataforma de origen.
    pub platform: Platform,
    /// Momento en que SYON recibió el evento, no el que declare la plataforma.
    pub received_at: Timestamp,
    /// Qué ocurrió.
    pub kind: EventKind,
}

/// Tipo de evento. Un evento que el adaptador no sabe interpretar llega como
/// [`EventKind::Unknown`], sin su contenido original.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventKind {
    /// Mensaje de chat.
    Chat(ChatMessage),
    /// Un mensaje de chat fue borrado.
    ChatMessageDeleted {
        /// Mensaje borrado.
        id: MessageId,
    },
    /// Un usuario fue baneado o expulsado temporalmente.
    UserBanned {
        /// Usuario afectado.
        user: User,
        /// Quien aplicó la sanción, si la plataforma lo indica.
        by: Option<User>,
        /// `true` si es un ban permanente; `false` si es un timeout.
        permanent: bool,
    },
    /// Alguien se suscribió o renovó su suscripción.
    Subscription {
        /// Suscriptor.
        user: User,
        /// Meses acumulados de suscripción.
        months: u32,
    },
    /// Alguien regaló suscripciones.
    GiftedSubs {
        /// Quien regala.
        gifter: User,
        /// Cantidad de suscripciones regaladas.
        count: u32,
    },
    /// Alguien canjeó una recompensa del canal.
    RewardRedeemed {
        /// Quien la canjeó.
        user: User,
        /// Título de la recompensa.
        title: String,
        /// Texto que escribió al canjearla, si la recompensa lo pide.
        input: Option<String>,
    },
    /// Alguien empezó a seguir el canal. Lo entregan las plataformas que avisan de cada
    /// seguidor; las que solo informan del total usan [`EventKind::FollowersUpdated`].
    Followed {
        /// Nuevo seguidor.
        user: User,
    },
    /// Cambió el total de seguidores del canal.
    FollowersUpdated {
        /// Total de seguidores.
        count: u64,
    },
    /// Una encuesta del canal empezó o cambió (votos, tiempo restante).
    PollUpdated(PollSnapshot),
    /// La encuesta del canal terminó o se borró.
    PollDeleted,
    /// El canal fijó un mensaje o cambió el que tenía fijado.
    PinnedMessageUpdated(PinnedMessage),
    /// El canal retiró su mensaje fijado.
    PinnedMessageCleared,
    /// El directo comenzó.
    StreamStarted {
        /// Título del directo, si la plataforma lo indica.
        title: Option<String>,
    },
    /// El directo terminó.
    StreamEnded,
    /// Evento que el adaptador no supo interpretar.
    Unknown {
        /// Nombre del evento tal como lo entrega la plataforma.
        name: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat(id: &str) -> ChatMessage {
        ChatMessage {
            id: MessageId::new(id),
            author: User::new("ana"),
            author_id: None,
            roles: ChatRoles::default(),
            is_self: None,
            text: "hola".to_owned(),
            emotes: Vec::new(),
            color: None,
        }
    }

    #[test]
    fn chat_guarda_identidad_roles_y_conocimiento_de_autoria() {
        let message = ChatMessage {
            id: MessageId::new("m1"),
            author: User::new("ana"),
            author_id: Some("42".to_owned()),
            roles: ChatRoles {
                broadcaster: false,
                moderator: true,
                vip: false,
                subscriber: true,
            },
            is_self: Some(false),
            text: "!hola".to_owned(),
            emotes: Vec::new(),
            color: None,
        };

        assert_eq!(message.author_id.as_deref(), Some("42"));
        assert!(message.roles.moderator);
        assert!(message.roles.subscriber);
        assert_eq!(message.is_self, Some(false));
    }

    #[test]
    fn el_evento_se_comparte_entre_hilos() {
        fn assert_send_sync<T: Send + Sync + Clone>() {}
        assert_send_sync::<Event>();
    }

    #[test]
    fn un_borrado_se_refiere_al_mensaje_por_su_id() {
        let message = chat("m1");
        let deleted = EventKind::ChatMessageDeleted {
            id: MessageId::new("m1"),
        };
        assert_eq!(
            deleted,
            EventKind::ChatMessageDeleted {
                id: message.id.clone()
            }
        );
        assert_ne!(
            deleted,
            EventKind::ChatMessageDeleted {
                id: MessageId::new("m2")
            }
        );
    }

    #[test]
    fn los_eventos_se_comparan_por_valor() {
        let at = Timestamp::from_unix_ms(10);
        let kick = Event {
            platform: Platform::Kick,
            received_at: at,
            kind: EventKind::Chat(chat("m1")),
        };
        let twitch = Event {
            platform: Platform::Twitch,
            ..kick.clone()
        };
        assert_eq!(kick, kick.clone());
        assert_ne!(kick, twitch);
    }

    #[test]
    fn un_seguidor_nuevo_y_el_total_son_eventos_distintos() {
        let followed = EventKind::Followed {
            user: User::new("ana"),
        };
        assert_eq!(
            followed,
            EventKind::Followed {
                user: User::new("ana")
            }
        );
        assert_ne!(followed, EventKind::FollowersUpdated { count: 1 });
    }

    #[test]
    fn chat_message_keeps_emotes_and_color_and_offsets_are_utf8_bytes() {
        // «é» ocupa dos bytes, así que el emote empieza en el byte 7 y no en el carácter 6.
        let text = "héllo Kappa!";
        let start = text.find("Kappa").unwrap();
        let message = ChatMessage {
            emotes: vec![ChatEmote {
                id: "25".to_owned(),
                text: "Kappa".to_owned(),
                start,
                end: start + "Kappa".len(),
            }],
            color: Some("#ff4500".to_owned()),
            text: text.to_owned(),
            ..chat("m1")
        };

        let emote = &message.emotes[0];
        assert_eq!(start, 7);
        assert_eq!(&message.text[emote.start..emote.end], "Kappa");
        assert_eq!(emote.id, "25");
        assert_eq!(message.color.as_deref(), Some("#ff4500"));
    }

    #[test]
    fn poll_lifecycle_events_are_distinct() {
        let snapshot = PollSnapshot {
            title: "¿Jugamos?".to_owned(),
            options: vec![
                PollOption {
                    label: "Sí".to_owned(),
                    votes: 3,
                },
                PollOption {
                    label: "No".to_owned(),
                    votes: 1,
                },
            ],
            duration_seconds: Some(30),
            remaining_seconds: None,
        };
        let updated = EventKind::PollUpdated(snapshot.clone());

        assert_eq!(updated, EventKind::PollUpdated(snapshot.clone()));
        assert_ne!(updated, EventKind::PollDeleted);
        let more_votes = PollSnapshot {
            options: vec![PollOption {
                votes: 4,
                ..snapshot.options[0].clone()
            }],
            ..snapshot
        };
        assert_ne!(updated, EventKind::PollUpdated(more_votes));
    }

    #[test]
    fn pinned_message_can_be_cleared() {
        let pinned = EventKind::PinnedMessageUpdated(PinnedMessage {
            author: User::new("ana"),
            text: "Reglas del canal".to_owned(),
        });

        assert_ne!(pinned, EventKind::PinnedMessageCleared);
        assert_eq!(
            EventKind::PinnedMessageCleared,
            EventKind::PinnedMessageCleared
        );
    }

    #[test]
    fn el_texto_del_id_se_conserva() {
        assert_eq!(MessageId::new("abc").as_str(), "abc");
    }
}
