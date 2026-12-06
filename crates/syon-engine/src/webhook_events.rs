//! De un [`Event`] del dominio al evento de webhook que viaja por la red (diseño 014, sección 5).
//!
//! La traducción es pura: no toca la red ni el disco. Un evento que no tiene tipo de webhook
//! (un borrado, una sanción, la encuesta, el mensaje fijado) no se traduce.

use std::{fmt::Write, time::SystemTime};
use syon_app::{WebhookEvent, WebhookEventType, WebhookPlatform, WebhookValue};
use syon_domain::{Event, EventKind, Timestamp};

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
}

/// Identificador aleatorio de 128 bits en hexadecimal (32 caracteres). El receptor lo usa para
/// deduplicar.
pub(crate) fn new_event_id() -> String {
    hex(&rand::random::<[u8; 16]>())
}

/// Identificador aleatorio de un destino de webhooks (128 bits en hexadecimal).
pub fn new_webhook_endpoint_id() -> String {
    new_event_id()
}

/// Secreto de firma aleatorio de 256 bits en hexadecimal (64 caracteres), para `--generate-secret`.
pub fn generate_webhook_secret() -> String {
    hex(&rand::random::<[u8; 32]>())
}

fn text(value: &str) -> WebhookValue {
    WebhookValue::Text(value.to_owned())
}

/// Traduce `event`; `None` si no tiene tipo de webhook. `id` es el identificador del evento, el
/// mismo para todos los destinos que lo reciben.
pub(crate) fn translate(event: &Event, id: String) -> Option<WebhookEvent> {
    let (kind, data) = match &event.kind {
        EventKind::Chat(message) => (
            WebhookEventType::Chat,
            vec![
                ("username", text(&message.author.name)),
                ("message", text(&message.text)),
                ("message_id", text(message.id.as_str())),
            ],
        ),
        EventKind::Subscription { user, months } => (
            WebhookEventType::Subscription,
            vec![
                ("username", text(&user.name)),
                ("months", WebhookValue::Number(u64::from(*months))),
            ],
        ),
        EventKind::GiftedSubs { gifter, count } => (
            WebhookEventType::SubGift,
            vec![
                ("username", text(&gifter.name)),
                ("count", WebhookValue::Number(u64::from(*count))),
            ],
        ),
        EventKind::Followed { user } => (
            WebhookEventType::Follow,
            vec![("username", text(&user.name))],
        ),
        EventKind::FollowersUpdated { count } => (
            WebhookEventType::Followers,
            vec![("count", WebhookValue::Number(*count))],
        ),
        EventKind::RewardRedeemed { user, title, input } => {
            let mut data = vec![("username", text(&user.name)), ("title", text(title))];
            if let Some(input) = input.as_deref().filter(|input| !input.trim().is_empty()) {
                data.push(("message", text(input)));
            }
            (WebhookEventType::Reward, data)
        }
        EventKind::StreamStarted { title } => (
            WebhookEventType::StreamStarted,
            title
                .as_deref()
                .filter(|title| !title.trim().is_empty())
                .map(|title| vec![("title", text(title))])
                .unwrap_or_default(),
        ),
        EventKind::StreamEnded => (WebhookEventType::StreamEnded, Vec::new()),
        EventKind::ChatMessageDeleted { .. }
        | EventKind::UserBanned { .. }
        | EventKind::PollUpdated(_)
        | EventKind::PollDeleted
        | EventKind::PinnedMessageUpdated(_)
        | EventKind::PinnedMessageCleared
        | EventKind::Unknown { .. } => return None,
    };
    Some(WebhookEvent {
        id,
        kind,
        platform: WebhookPlatform::from(event.platform),
        timestamp_ms: event.received_at.as_unix_ms(),
        data,
    })
}

/// Evento `test` del envío de prueba: no se suscribe ni pasa por la cola.
pub fn webhook_test_event() -> WebhookEvent {
    WebhookEvent {
        id: new_event_id(),
        kind: WebhookEventType::Test,
        platform: WebhookPlatform::App,
        timestamp_ms: Timestamp::from(SystemTime::now()).as_unix_ms(),
        data: vec![("username", text("SYON")), ("message", text("Test ping"))],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use syon_domain::{ChatMessage, ChatRoles, MessageId, Platform, PollSnapshot, User};

    fn event(kind: EventKind) -> Event {
        Event {
            platform: Platform::Twitch,
            received_at: Timestamp::from_unix_ms(1_764_890_000_000),
            kind,
        }
    }

    fn translated(kind: EventKind) -> WebhookEvent {
        translate(&event(kind), "id".to_owned()).unwrap()
    }

    fn data(event: &WebhookEvent) -> Vec<(&'static str, WebhookValue)> {
        event.data.clone()
    }

    #[test]
    fn el_chat_lleva_usuario_texto_e_identificador() {
        let chat = translated(EventKind::Chat(ChatMessage {
            id: MessageId::new("m1"),
            author: User::new("ana"),
            author_id: Some("42".to_owned()),
            roles: ChatRoles::default(),
            is_self: None,
            text: "hola".to_owned(),
            emotes: Vec::new(),
            color: None,
        }));
        assert_eq!(chat.kind, WebhookEventType::Chat);
        assert_eq!(chat.platform, WebhookPlatform::Twitch);
        assert_eq!(chat.timestamp_ms, 1_764_890_000_000);
        assert_eq!(chat.id, "id");
        assert_eq!(
            data(&chat),
            [
                ("username", text("ana")),
                ("message", text("hola")),
                ("message_id", text("m1"))
            ]
        );
    }

    #[test]
    fn la_suscripcion_lleva_los_meses_sin_distinguir_renovaciones() {
        let sub = translated(EventKind::Subscription {
            user: User::new("ana"),
            months: 7,
        });
        assert_eq!(sub.kind, WebhookEventType::Subscription);
        assert_eq!(
            data(&sub),
            [
                ("username", text("ana")),
                ("months", WebhookValue::Number(7))
            ]
        );
    }

    #[test]
    fn los_regalos_llevan_a_quien_regala_y_la_cantidad() {
        let gift = translated(EventKind::GiftedSubs {
            gifter: User::new("bob"),
            count: 5,
        });
        assert_eq!(gift.kind, WebhookEventType::SubGift);
        assert_eq!(
            data(&gift),
            [
                ("username", text("bob")),
                ("count", WebhookValue::Number(5))
            ]
        );
    }

    #[test]
    fn el_seguidor_y_el_total_de_seguidores_son_tipos_distintos() {
        let follow = translated(EventKind::Followed {
            user: User::new("eva"),
        });
        assert_eq!(follow.kind, WebhookEventType::Follow);
        assert_eq!(data(&follow), [("username", text("eva"))]);
        let total = translated(EventKind::FollowersUpdated { count: 1234 });
        assert_eq!(total.kind, WebhookEventType::Followers);
        assert_eq!(data(&total), [("count", WebhookValue::Number(1234))]);
    }

    #[test]
    fn el_canje_lleva_el_texto_solo_si_lo_hay() {
        let with_text = translated(EventKind::RewardRedeemed {
            user: User::new("ana"),
            title: "Hidratarse".to_owned(),
            input: Some("agua".to_owned()),
        });
        assert_eq!(
            data(&with_text),
            [
                ("username", text("ana")),
                ("title", text("Hidratarse")),
                ("message", text("agua"))
            ]
        );
        for input in [None, Some("   ".to_owned())] {
            let without = translated(EventKind::RewardRedeemed {
                user: User::new("ana"),
                title: "Hidratarse".to_owned(),
                input,
            });
            assert_eq!(without.kind, WebhookEventType::Reward);
            assert_eq!(
                data(&without),
                [("username", text("ana")), ("title", text("Hidratarse"))]
            );
        }
    }

    #[test]
    fn el_directo_lleva_su_titulo_si_lo_hay() {
        let started = translated(EventKind::StreamStarted {
            title: Some("Hoy: Rust".to_owned()),
        });
        assert_eq!(started.kind, WebhookEventType::StreamStarted);
        assert_eq!(data(&started), [("title", text("Hoy: Rust"))]);
        let untitled = translated(EventKind::StreamStarted { title: None });
        assert!(untitled.data.is_empty());
        let ended = translated(EventKind::StreamEnded);
        assert_eq!(ended.kind, WebhookEventType::StreamEnded);
        assert!(ended.data.is_empty());
    }

    #[test]
    fn lo_que_no_tiene_tipo_de_webhook_no_se_traduce() {
        let poll = PollSnapshot {
            title: "¿?".to_owned(),
            options: Vec::new(),
            duration_seconds: None,
            remaining_seconds: None,
        };
        for kind in [
            EventKind::ChatMessageDeleted {
                id: MessageId::new("m1"),
            },
            EventKind::UserBanned {
                user: User::new("x"),
                by: None,
                permanent: true,
            },
            EventKind::PollUpdated(poll),
            EventKind::PollDeleted,
            EventKind::PinnedMessageCleared,
            EventKind::Unknown {
                name: "raid".to_owned(),
            },
        ] {
            assert!(translate(&event(kind), "id".to_owned()).is_none());
        }
    }

    #[test]
    fn el_identificador_son_32_caracteres_hexadecimales_distintos_cada_vez() {
        let (a, b) = (new_event_id(), new_event_id());
        assert_eq!(a.len(), 32);
        assert!(
            a.bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        );
        assert_ne!(a, b);
    }

    #[test]
    fn el_secreto_generado_son_64_caracteres_hexadecimales_distintos_cada_vez() {
        let (a, b) = (generate_webhook_secret(), generate_webhook_secret());
        assert_eq!(a.len(), 64);
        assert!(
            a.bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        );
        assert_ne!(a, b);
        let id = new_webhook_endpoint_id();
        assert_eq!(id.len(), 32);
        assert_ne!(id, new_webhook_endpoint_id());
    }

    #[test]
    fn el_evento_de_prueba_es_de_la_aplicacion_y_no_se_suscribe() {
        let test = webhook_test_event();
        assert_eq!(test.kind, WebhookEventType::Test);
        assert_eq!(test.platform, WebhookPlatform::App);
        assert!(test.timestamp_ms > 1_700_000_000_000);
        assert_eq!(
            test.data,
            [("username", text("SYON")), ("message", text("Test ping"))]
        );
    }
}
