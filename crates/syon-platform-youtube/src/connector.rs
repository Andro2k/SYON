//! Mantiene la lectura del chat y publica cada mensaje nuevo en el [`EventSink`].

use crate::{ChatError, ChatMessage, LiveChat, YouTubeAvatars, parse::Source};
use std::{
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, SystemTime},
};
use syon_app::{ConnectionStatus, EventSink, PlatformConnector};
use syon_domain::{
    ChatMessage as DomainMessage, ChatRoles, Event, EventKind, MessageId, Platform, Timestamp, User,
};
use tokio::{runtime::Handle, task::AbortHandle};

const FIRST_DELAY: Duration = Duration::from_secs(2);
const MAX_DELAY: Duration = Duration::from_secs(60);

type Status = Arc<Mutex<ConnectionStatus>>;

fn set(status: &Status, value: ConnectionStatus) {
    *status.lock().unwrap_or_else(PoisonError::into_inner) = value;
}

/// Conector del chat de un directo de YouTube.
pub struct YouTubeConnector {
    status: Status,
    task: AbortHandle,
    avatars: Arc<YouTubeAvatars>,
}

impl YouTubeConnector {
    /// Empieza a leer en el runtime de `handle` y vuelve enseguida. Falla si `video` no es un enlace,
    /// un identificador de vídeo ni un `@usuario`.
    pub fn start(
        handle: &Handle,
        video: &str,
        sink: Arc<dyn EventSink>,
    ) -> Result<Self, ChatError> {
        Source::parse(video).ok_or(ChatError::InvalidVideo)?;
        let video = video.trim().to_owned();
        let status = Arc::new(Mutex::new(ConnectionStatus::Connecting));
        let avatars = Arc::new(YouTubeAvatars::default());
        let task = handle
            .spawn(run(video, sink, Arc::clone(&status), Arc::clone(&avatars)))
            .abort_handle();
        Ok(Self {
            status,
            task,
            avatars,
        })
    }

    /// Consulta de las fotos de quienes escriben en este chat.
    #[must_use]
    pub fn avatars(&self) -> Arc<YouTubeAvatars> {
        Arc::clone(&self.avatars)
    }
}

impl PlatformConnector for YouTubeConnector {
    fn platform(&self) -> Platform {
        Platform::YouTube
    }

    fn status(&self) -> ConnectionStatus {
        *self.status.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn stop(&self) {
        self.task.abort();
        set(&self.status, ConnectionStatus::Disconnected);
    }
}

impl Drop for YouTubeConnector {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Lee hasta que el chat termina; ante cualquier otro fallo reintenta con espera creciente.
async fn run(
    video: String,
    sink: Arc<dyn EventSink>,
    status: Status,
    avatars: Arc<YouTubeAvatars>,
) {
    let mut attempt = 0;
    let mut delay = FIRST_DELAY;
    loop {
        let error = match LiveChat::connect(&video).await {
            Ok(mut chat) => {
                // La primera tanda es el historial: se descarta para no releer mensajes viejos.
                match chat.next_messages().await {
                    Ok(_) => {
                        set(&status, ConnectionStatus::Connected);
                        attempt = 0;
                        delay = FIRST_DELAY;
                        forward(&mut chat, sink.as_ref(), &avatars).await
                    }
                    Err(error) => error,
                }
            }
            Err(error) => error,
        };
        // Con un `@usuario` se sigue esperando: el canal puede abrir otro directo.
        let one_video = matches!(Source::parse(&video), Some(Source::Video(_)));
        if one_video && matches!(error, ChatError::Ended) {
            log::info!("youtube: el chat terminó");
            set(&status, ConnectionStatus::Disconnected);
            return;
        }
        attempt += 1;
        log::warn!("youtube: {error}; reintento {attempt} en {delay:?}");
        set(&status, ConnectionStatus::Reconnecting { attempt });
        tokio::time::sleep(delay).await;
        delay = (delay * 2).min(MAX_DELAY);
    }
}

/// Publica los mensajes hasta el primer fallo, que devuelve.
async fn forward(chat: &mut LiveChat, sink: &dyn EventSink, avatars: &YouTubeAvatars) -> ChatError {
    loop {
        match chat.next_messages().await {
            Ok(messages) => {
                for message in messages {
                    // Antes de publicar: quien reciba el mensaje pide la foto enseguida.
                    avatars.remember(&message.author_channel_id, &message.author_photo);
                    sink.publish(event(message));
                }
            }
            Err(error) => return error,
        }
    }
}

fn event(message: ChatMessage) -> Event {
    // Un Super Chat sin texto muestra al menos su importe.
    let text = match message.amount {
        Some(amount) if message.text.is_empty() => amount,
        _ => message.text,
    };
    let author = message.author.strip_prefix('@').unwrap_or(&message.author);
    Event {
        platform: Platform::YouTube,
        received_at: Timestamp::from(SystemTime::now()),
        kind: EventKind::Chat(DomainMessage {
            id: MessageId::new(message.id),
            author: User::new(author),
            author_id: Some(message.author_channel_id).filter(|id| !id.is_empty()),
            roles: ChatRoles {
                broadcaster: message.is_owner,
                moderator: message.is_moderator,
                vip: false,
                subscriber: message.is_member,
            },
            // SYON no escribe en YouTube, así que ningún mensaje es suyo; con `None` quedaría fuera de
            // los comandos.
            is_self: Some(false),
            text,
            emotes: Vec::new(),
            color: None,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traduce_el_autor_los_roles_y_el_importe_sin_texto() {
        let event = event(ChatMessage {
            id: "1".to_owned(),
            author: "@ana".to_owned(),
            is_member: true,
            amount: Some("$5.00".to_owned()),
            ..ChatMessage::default()
        });
        let EventKind::Chat(chat) = event.kind else {
            panic!("se esperaba un mensaje de chat");
        };
        assert_eq!(chat.author.name, "ana");
        assert_eq!(chat.author_id, None);
        assert_eq!(chat.text, "$5.00");
        assert!(chat.roles.subscriber);
    }
}
