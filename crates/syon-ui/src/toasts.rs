//! Avisos de la esquina superior derecha: qué eventos del bus merecen uno y con qué texto. Es lógica pura, sin GPUI:
//! `UiState` guarda los avisos pendientes y la ventana (`shell`) los recoge y los dibuja con las notificaciones de GPUI
//! Kit. El texto se resuelve al mostrar el aviso y no al crearlo, para que un cambio de idioma se vea (ADR-0040).

use crate::i18n::t;
use std::collections::VecDeque;
use syon_domain::{Event, EventKind, Platform};

/// Avisos que se guardan como máximo mientras la ventana no los recoge. Una ráfaga (una raid con cientos de seguidores)
/// no llena la pantalla: al pasar el límite se descarta el más antiguo.
const MAX_PENDING: usize = 8;

/// Qué tono tiene un aviso; la ventana lo traduce al color y al icono de la notificación.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastLevel {
    /// Algo que ocurrió y conviene saber.
    Info,
    /// Algo bueno para el canal.
    Success,
}

/// Un evento del canal que merece un aviso, con lo que hace falta para escribirlo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Toast {
    /// Alguien empezó a seguir el canal.
    Followed {
        /// Plataforma del canal.
        platform: Platform,
        /// Nombre visible del seguidor.
        user: String,
    },
    /// Alguien se suscribió o renovó.
    Subscription {
        /// Plataforma del canal.
        platform: Platform,
        /// Nombre visible del suscriptor.
        user: String,
        /// Meses acumulados.
        months: u32,
    },
    /// Alguien regaló suscripciones.
    GiftedSubs {
        /// Plataforma del canal.
        platform: Platform,
        /// Nombre visible de quien regala.
        gifter: String,
        /// Cantidad regalada.
        count: u32,
    },
    /// Alguien canjeó una recompensa.
    RewardRedeemed {
        /// Plataforma del canal.
        platform: Platform,
        /// Nombre visible de quien canjea.
        user: String,
        /// Título de la recompensa.
        title: String,
    },
    /// El directo comenzó.
    StreamStarted {
        /// Plataforma del canal.
        platform: Platform,
        /// Título del directo, si la plataforma lo da y no viene vacío.
        title: Option<String>,
    },
    /// El directo terminó.
    StreamEnded {
        /// Plataforma del canal.
        platform: Platform,
    },
}

impl Toast {
    /// El aviso que merece `event`, o `None` si no merece ninguno. El chat no avisa: ya se ve en su pantalla y
    /// llenaría la esquina.
    pub fn from_event(event: &Event) -> Option<Self> {
        let platform = event.platform;
        match &event.kind {
            EventKind::Followed { user } => Some(Self::Followed {
                platform,
                user: user.name.clone(),
            }),
            EventKind::Subscription { user, months } => Some(Self::Subscription {
                platform,
                user: user.name.clone(),
                months: *months,
            }),
            EventKind::GiftedSubs { gifter, count } => Some(Self::GiftedSubs {
                platform,
                gifter: gifter.name.clone(),
                count: *count,
            }),
            EventKind::RewardRedeemed { user, title, .. } => Some(Self::RewardRedeemed {
                platform,
                user: user.name.clone(),
                title: title.clone(),
            }),
            EventKind::StreamStarted { title } => Some(Self::StreamStarted {
                platform,
                title: title
                    .as_ref()
                    .filter(|title| !title.trim().is_empty())
                    .cloned(),
            }),
            EventKind::StreamEnded => Some(Self::StreamEnded { platform }),
            _ => None,
        }
    }

    /// Tono del aviso.
    pub const fn level(&self) -> ToastLevel {
        match self {
            Self::Followed { .. } | Self::StreamEnded { .. } => ToastLevel::Info,
            Self::Subscription { .. }
            | Self::GiftedSubs { .. }
            | Self::RewardRedeemed { .. }
            | Self::StreamStarted { .. } => ToastLevel::Success,
        }
    }

    /// Título del aviso, en el idioma activo.
    pub fn title(&self) -> String {
        match self {
            Self::Followed { .. } => t!("toast-followed-title"),
            Self::Subscription { .. } => t!("toast-subscription-title"),
            Self::GiftedSubs { .. } => t!("toast-gifted-title"),
            Self::RewardRedeemed { .. } => t!("toast-reward-title"),
            Self::StreamStarted { .. } => t!("toast-stream-started-title"),
            Self::StreamEnded { .. } => t!("toast-stream-ended-title"),
        }
    }

    /// Texto del aviso, en el idioma activo.
    pub fn message(&self) -> String {
        match self {
            Self::Followed { platform, user } => t!(
                "toast-followed-message",
                user = user,
                platform = platform_name(*platform)
            ),
            Self::Subscription {
                platform,
                user,
                months,
            } => t!(
                "toast-subscription-message",
                user = user,
                months = *months,
                platform = platform_name(*platform)
            ),
            Self::GiftedSubs {
                platform,
                gifter,
                count,
            } => t!(
                "toast-gifted-message",
                gifter = gifter,
                count = *count,
                platform = platform_name(*platform)
            ),
            Self::RewardRedeemed {
                platform,
                user,
                title,
            } => t!(
                "toast-reward-message",
                user = user,
                title = title,
                platform = platform_name(*platform)
            ),
            Self::StreamStarted {
                platform,
                title: Some(title),
            } => t!(
                "toast-stream-started-titled",
                platform = platform_name(*platform),
                title = title
            ),
            Self::StreamStarted {
                platform,
                title: None,
            } => t!(
                "toast-stream-started-message",
                platform = platform_name(*platform)
            ),
            Self::StreamEnded { platform } => {
                t!(
                    "toast-stream-ended-message",
                    platform = platform_name(*platform)
                )
            }
        }
    }
}

/// Avisos que esperan a que la ventana los recoja. Acotada: si la ventana tarda, se pierden los más antiguos.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToastQueue {
    pending: VecDeque<Toast>,
}

impl ToastQueue {
    /// Deja un aviso en espera; con la cola llena descarta el más antiguo.
    pub fn push(&mut self, toast: Toast) {
        if self.pending.len() == MAX_PENDING {
            self.pending.pop_front();
        }
        self.pending.push_back(toast);
    }

    /// Entrega los avisos en espera, del más antiguo al más nuevo, y deja la cola vacía.
    pub fn take(&mut self) -> Vec<Toast> {
        self.pending.drain(..).collect()
    }

    /// `true` si no hay ningún aviso esperando.
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }
}

/// Nombre de la plataforma tal como se escribe en un aviso.
const fn platform_name(platform: Platform) -> &'static str {
    match platform {
        Platform::Kick => "Kick",
        Platform::Twitch => "Twitch",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use syon_domain::{ChatMessage, ChatRoles, MessageId, Timestamp, User};

    fn event(kind: EventKind) -> Event {
        Event {
            platform: Platform::Twitch,
            received_at: Timestamp::from_unix_ms(1),
            kind,
        }
    }

    fn followed(user: &str) -> Toast {
        Toast::Followed {
            platform: Platform::Kick,
            user: user.to_owned(),
        }
    }

    #[test]
    fn los_eventos_del_canal_se_convierten_en_aviso() {
        let followed = Toast::from_event(&event(EventKind::Followed {
            user: User::new("ana"),
        }));
        assert_eq!(
            followed,
            Some(Toast::Followed {
                platform: Platform::Twitch,
                user: "ana".to_owned()
            })
        );
        let sub = Toast::from_event(&event(EventKind::Subscription {
            user: User::new("luis"),
            months: 3,
        }));
        assert_eq!(
            sub,
            Some(Toast::Subscription {
                platform: Platform::Twitch,
                user: "luis".to_owned(),
                months: 3
            })
        );
        let gift = Toast::from_event(&event(EventKind::GiftedSubs {
            gifter: User::new("eva"),
            count: 5,
        }));
        assert_eq!(
            gift,
            Some(Toast::GiftedSubs {
                platform: Platform::Twitch,
                gifter: "eva".to_owned(),
                count: 5
            })
        );
        let reward = Toast::from_event(&event(EventKind::RewardRedeemed {
            user: User::new("noa"),
            title: "Hidratarse".to_owned(),
            input: Some("ya".to_owned()),
        }));
        assert_eq!(
            reward,
            Some(Toast::RewardRedeemed {
                platform: Platform::Twitch,
                user: "noa".to_owned(),
                title: "Hidratarse".to_owned()
            })
        );
        assert_eq!(
            Toast::from_event(&event(EventKind::StreamEnded)),
            Some(Toast::StreamEnded {
                platform: Platform::Twitch
            })
        );
    }

    #[test]
    fn el_titulo_del_directo_vacio_no_cuenta() {
        let blank = Toast::from_event(&event(EventKind::StreamStarted {
            title: Some("   ".to_owned()),
        }));
        assert_eq!(
            blank,
            Some(Toast::StreamStarted {
                platform: Platform::Twitch,
                title: None
            })
        );
        let titled = Toast::from_event(&event(EventKind::StreamStarted {
            title: Some("Rust en directo".to_owned()),
        }));
        assert_eq!(
            titled,
            Some(Toast::StreamStarted {
                platform: Platform::Twitch,
                title: Some("Rust en directo".to_owned())
            })
        );
    }

    #[test]
    fn el_chat_y_lo_que_no_es_del_canal_no_avisan() {
        let chat = EventKind::Chat(ChatMessage {
            id: MessageId::new("1"),
            author: User::new("ana"),
            author_id: None,
            roles: ChatRoles::default(),
            is_self: None,
            text: "hola".to_owned(),
            emotes: Vec::new(),
            color: None,
        });
        assert_eq!(Toast::from_event(&event(chat)), None);
        assert_eq!(Toast::from_event(&event(EventKind::PollDeleted)), None);
        let followers = EventKind::FollowersUpdated { count: 10 };
        assert_eq!(Toast::from_event(&event(followers)), None);
    }

    #[test]
    fn todos_los_avisos_tienen_titulo_y_texto_en_el_idioma_activo() {
        let toasts = [
            followed("ana"),
            Toast::Subscription {
                platform: Platform::Kick,
                user: "luis".to_owned(),
                months: 1,
            },
            Toast::Subscription {
                platform: Platform::Kick,
                user: "luis".to_owned(),
                months: 6,
            },
            Toast::GiftedSubs {
                platform: Platform::Twitch,
                gifter: "eva".to_owned(),
                count: 1,
            },
            Toast::GiftedSubs {
                platform: Platform::Twitch,
                gifter: "eva".to_owned(),
                count: 10,
            },
            Toast::RewardRedeemed {
                platform: Platform::Kick,
                user: "noa".to_owned(),
                title: "Hidratarse".to_owned(),
            },
            Toast::StreamStarted {
                platform: Platform::Kick,
                title: Some("Rust".to_owned()),
            },
            Toast::StreamStarted {
                platform: Platform::Kick,
                title: None,
            },
            Toast::StreamEnded {
                platform: Platform::Twitch,
            },
        ];
        for toast in toasts {
            // Una clave que falta se devuelve a sí misma: todas empiezan por `toast-`.
            assert!(!toast.title().starts_with("toast-"), "{toast:?}");
            assert!(!toast.message().starts_with("toast-"), "{toast:?}");
        }
    }

    #[test]
    fn el_texto_lleva_el_nombre_y_la_plataforma() {
        let message = followed("ana").message();
        assert!(message.contains("ana"), "{message}");
        assert!(message.contains("Kick"), "{message}");
        let months = Toast::Subscription {
            platform: Platform::Kick,
            user: "luis".to_owned(),
            months: 6,
        }
        .message();
        assert!(months.contains('6'), "{months}");
    }

    #[test]
    fn la_cola_entrega_en_orden_y_se_vacia() {
        let mut queue = ToastQueue::default();
        assert!(queue.is_empty());
        queue.push(followed("a"));
        queue.push(followed("b"));
        assert_eq!(queue.take(), [followed("a"), followed("b")]);
        assert!(queue.is_empty());
        assert!(queue.take().is_empty());
    }

    #[test]
    fn la_cola_llena_descarta_el_aviso_mas_antiguo() {
        let mut queue = ToastQueue::default();
        for n in 0..MAX_PENDING + 3 {
            queue.push(followed(&n.to_string()));
        }
        let taken = queue.take();
        assert_eq!(taken.len(), MAX_PENDING);
        assert_eq!(taken.first(), Some(&followed("3")));
        assert_eq!(
            taken.last(),
            Some(&followed(&(MAX_PENDING + 2).to_string()))
        );
    }
}
