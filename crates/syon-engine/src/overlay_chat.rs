//! El chat del overlay: un consumidor del bus que convierte cada mensaje de chat en una línea para las
//! pantallas y la publica sin esperar a nadie (diseño 009, sección 6).
//!
//! El bus nunca espera a este consumidor: lee de su propia cola y `publish` no bloquea. Los filtros por
//! plataforma y por comandos los aplica la propia página (`platforms=` y `commands=show`).

use crate::{EventBus, avatars::AvatarService};
use std::sync::Arc;
use syon_app::{AvatarKey, OverlayChatLine, OverlayEvent, OverlayPublisher};
use syon_domain::{ChatMessage, EventKind, Platform};
use tokio::{runtime::Handle, task::JoinHandle};

/// Capacidad de la cola de eventos de este consumidor.
const QUEUE_CAPACITY: usize = 256;

/// Convierte un mensaje de chat en la línea que reciben las pantallas.
///
/// Un mensaje es un comando si empieza por el prefijo de `[chat]` y le sigue algo que no sea un espacio:
/// el prefijo solo («!») o seguido de un espacio no lo es.
pub(crate) fn chat_line(
    platform: Platform,
    message: &ChatMessage,
    prefix: &str,
) -> OverlayChatLine {
    OverlayChatLine {
        message_id: message.id.as_str().to_owned(),
        author_id: message.author_id.clone().unwrap_or_default(),
        platform,
        author: message.author.name.clone(),
        color: message.color.clone(),
        roles: message.roles,
        text: message.text.clone(),
        emotes: message.emotes.clone(),
        is_command: is_command(&message.text, prefix),
    }
}

/// Lo que hay que quitar de las pantallas por una acción de moderación.
fn removal(platform: Platform, kind: &EventKind) -> Option<OverlayEvent> {
    match kind {
        EventKind::ChatMessageDeleted { id } => Some(OverlayEvent::ChatDeleted {
            platform,
            message_id: id.as_str().to_owned(),
        }),
        EventKind::UserBanned { user, .. } => Some(OverlayEvent::ChatUserRemoved {
            platform,
            name: user.name.clone(),
        }),
        _ => None,
    }
}

/// El aviso que el chat muestra por una suscripción o un regalo.
fn notice(platform: Platform, kind: &EventKind) -> Option<OverlayEvent> {
    let (user, gift, count) = match kind {
        EventKind::Subscription { user, months } => (user, false, *months),
        EventKind::GiftedSubs { gifter, count } => (gifter, true, *count),
        _ => return None,
    };
    Some(OverlayEvent::ChatNotice {
        platform,
        user: user.name.clone(),
        gift,
        count,
    })
}

/// Si `text` es un comando: el prefijo seguido de algo que no sea un espacio.
pub(crate) fn is_command(text: &str, prefix: &str) -> bool {
    !prefix.is_empty()
        && text
            .strip_prefix(prefix)
            .and_then(|rest| rest.chars().next())
            .is_some_and(|next| !next.is_whitespace())
}

/// El consumidor del chat del overlay en marcha. Al soltarlo, detiene su tarea.
pub(crate) struct OverlayChatService {
    task: JoinHandle<()>,
}

impl OverlayChatService {
    /// Suscribe el consumidor `overlay_chat` al bus y lo lanza en `runtime`.
    pub(crate) fn start(
        runtime: &Handle,
        bus: &EventBus,
        publisher: Arc<dyn OverlayPublisher>,
        prefix: String,
        avatars: AvatarService,
    ) -> Self {
        let mut receiver = bus.subscribe("overlay_chat", QUEUE_CAPACITY);
        let handle = runtime.clone();
        let task = runtime.spawn(async move {
            while let Some(event) = receiver.recv().await {
                let extra = removal(event.platform, &event.kind)
                    .or_else(|| notice(event.platform, &event.kind));
                if let Some(extra) = extra {
                    if let Err(error) = publisher.publish(extra) {
                        log::debug!("overlay: no se pudo publicar un borrado o un aviso: {error}");
                    }
                    continue;
                }
                let EventKind::Chat(message) = &event.kind else {
                    continue;
                };
                let line = chat_line(event.platform, message, &prefix);
                // Cero pantallas (OBS cerrado) no es un error; solo un servidor que no puede ni intentarlo.
                if let Err(error) = publisher.publish(OverlayEvent::Chat(line)) {
                    log::debug!("overlay: no se pudo publicar una línea de chat: {error}");
                }
                // La línea no espera por el avatar: llega aparte cuando se resuelve.
                let Some(author_id) = message.author_id.clone() else {
                    continue;
                };
                let platform = event.platform;
                if let Some(key) = AvatarKey::new(platform, &author_id) {
                    let publisher = Arc::clone(&publisher);
                    avatars.resolve(&handle, key, move |resolution| {
                        if let Some(avatar) = resolution.avatar {
                            let _ = publisher.publish(OverlayEvent::ChatAvatar {
                                platform,
                                author_id,
                                url: avatar.source_url().to_owned(),
                            });
                        }
                    });
                }
            }
        });
        Self { task }
    }
}

impl Drop for OverlayChatService {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gifted_subscriptions_become_a_notice() {
        let gifted = EventKind::GiftedSubs {
            gifter: syon_domain::User::new("Ana"),
            count: 5,
        };
        assert_eq!(
            notice(Platform::Twitch, &gifted),
            Some(OverlayEvent::ChatNotice {
                platform: Platform::Twitch,
                user: "Ana".to_owned(),
                gift: true,
                count: 5,
            })
        );
        assert_eq!(notice(Platform::Twitch, &EventKind::StreamEnded), None);
    }

    #[test]
    fn a_ban_removes_the_user_and_other_events_remove_nothing() {
        let banned = EventKind::UserBanned {
            user: syon_domain::User::new("Ana"),
            by: None,
            permanent: false,
        };
        assert_eq!(
            removal(Platform::Kick, &banned),
            Some(OverlayEvent::ChatUserRemoved {
                platform: Platform::Kick,
                name: "Ana".to_owned(),
            })
        );
        assert_eq!(removal(Platform::Kick, &EventKind::StreamEnded), None);
    }
    use std::{sync::Mutex, time::Duration};
    use syon_app::{EventSink, OverlayError};
    use syon_domain::{ChatEmote, ChatRoles, Event, MessageId, Timestamp, User};
    use tokio::runtime::Runtime;

    fn message(text: &str) -> ChatMessage {
        ChatMessage {
            id: MessageId::new("m-1"),
            author: User::new("Ana"),
            author_id: None,
            roles: ChatRoles {
                moderator: true,
                ..ChatRoles::default()
            },
            is_self: None,
            text: text.to_owned(),
            emotes: Vec::new(),
            color: Some("#ff4500".to_owned()),
        }
    }

    fn event(platform: Platform, message: ChatMessage) -> Event {
        Event {
            platform,
            received_at: Timestamp::from_unix_ms(0),
            kind: EventKind::Chat(message),
        }
    }

    /// Publicador de prueba: recuerda lo que recibe.
    #[derive(Default)]
    struct Recorder {
        seen: Mutex<Vec<OverlayEvent>>,
        fail: bool,
    }

    impl OverlayPublisher for Recorder {
        fn publish(&self, event: OverlayEvent) -> Result<usize, OverlayError> {
            if self.fail {
                return Err(OverlayError::Unavailable);
            }
            self.seen.lock().unwrap().push(event);
            Ok(1)
        }
    }

    impl Recorder {
        fn lines(&self) -> Vec<OverlayChatLine> {
            self.seen
                .lock()
                .unwrap()
                .iter()
                .filter_map(|event| match event {
                    OverlayEvent::Chat(line) => Some(line.clone()),
                    _ => None,
                })
                .collect()
        }
    }

    fn wait_for(recorder: &Recorder, count: usize) {
        for _ in 0..200 {
            if recorder.seen.lock().unwrap().len() >= count {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("el overlay no recibió {count} eventos a tiempo");
    }

    #[test]
    fn chat_line_carries_author_color_roles_and_emotes() {
        let mut chat = message("héllo Kappa");
        chat.emotes = vec![ChatEmote {
            id: "25".to_owned(),
            text: "Kappa".to_owned(),
            start: 7,
            end: 12,
        }];
        let line = chat_line(Platform::Twitch, &chat, "!");

        assert_eq!(line.platform, Platform::Twitch);
        assert_eq!(line.author, "Ana");
        assert_eq!(line.color.as_deref(), Some("#ff4500"));
        assert!(line.roles.moderator && !line.roles.broadcaster);
        assert_eq!(line.text, "héllo Kappa");
        assert_eq!(line.emotes, chat.emotes);
        assert!(!line.is_command);
    }

    #[test]
    fn a_command_needs_the_prefix_followed_by_something() {
        for (text, prefix, expected) in [
            ("!hola", "!", true),
            ("!", "!", false),
            ("! hola", "!", false),
            ("!\thola", "!", false),
            ("hola !", "!", false),
            ("  !hola", "!", false),
            ("", "!", false),
            ("!hola", "", false),
            ("?quote", "?", true),
            (">>x", ">>", true),
            ("¡hola!", "¡", true),
        ] {
            assert_eq!(
                is_command(text, prefix),
                expected,
                "{text:?} con {prefix:?}"
            );
        }
    }

    #[test]
    fn the_service_publishes_chat_lines_and_ignores_other_events() {
        let runtime = Runtime::new().unwrap();
        let bus = EventBus::new();
        let recorder = Arc::new(Recorder::default());
        let _service = OverlayChatService::start(
            runtime.handle(),
            &bus,
            recorder.clone(),
            "!".to_owned(),
            AvatarService::start(&std::env::temp_dir(), runtime.handle()),
        );

        bus.publish(Event {
            platform: Platform::Kick,
            received_at: Timestamp::from_unix_ms(0),
            kind: EventKind::StreamEnded,
        });
        bus.publish(event(Platform::Kick, message("hola")));
        bus.publish(event(Platform::Twitch, message("!shoutout x")));
        wait_for(&recorder, 2);

        let lines = recorder.lines();
        assert_eq!(lines.len(), 2, "solo los mensajes de chat");
        assert_eq!(
            (lines[0].platform, lines[0].is_command),
            (Platform::Kick, false)
        );
        assert_eq!(
            (lines[1].platform, lines[1].is_command),
            (Platform::Twitch, true)
        );
    }

    #[test]
    fn an_unavailable_overlay_does_not_stop_the_consumer() {
        let runtime = Runtime::new().unwrap();
        let bus = EventBus::new();
        let broken = Arc::new(Recorder {
            fail: true,
            ..Recorder::default()
        });
        let _service = OverlayChatService::start(
            runtime.handle(),
            &bus,
            broken,
            "!".to_owned(),
            AvatarService::start(&std::env::temp_dir(), runtime.handle()),
        );
        for _ in 0..10 {
            bus.publish(event(Platform::Kick, message("hola")));
        }
        // Sigue suscrito y vivo tras fallar diez veces.
        std::thread::sleep(Duration::from_millis(100));
        assert!(bus.stats().iter().any(|s| s.name == "overlay_chat"));
    }

    #[test]
    fn dropping_the_service_unsubscribes_it_from_the_bus() {
        let runtime = Runtime::new().unwrap();
        let bus = EventBus::new();
        let service = OverlayChatService::start(
            runtime.handle(),
            &bus,
            Arc::new(Recorder::default()),
            "!".to_owned(),
            AvatarService::start(&std::env::temp_dir(), runtime.handle()),
        );
        assert!(bus.stats().iter().any(|s| s.name == "overlay_chat"));
        drop(service);
        // La tarea se aborta y suelta su receptor; el bus retira al consumidor en el siguiente evento.
        std::thread::sleep(Duration::from_millis(50));
        bus.publish(event(Platform::Kick, message("hola")));
        assert!(!bus.stats().iter().any(|s| s.name == "overlay_chat"));
    }
}
