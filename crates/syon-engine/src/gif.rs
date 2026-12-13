//! Comando `!gif` ([diseño 017](../../../docs/designs/017-gifs-de-giphy-en-el-chat.md)): escucha el chat, aplica
//! filtros, rol y esperas, y anuncia el GIF cuando llega. La red va en su propia tarea, así que el bus no espera.

use crate::{
    EventBus,
    commands::{authorized, filtered, parse_command},
    paths::AppPaths,
};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use syon_app::{ChatSettings, GifConfig, GifSearch};
use syon_assets_http::HttpGifSearch;
use syon_domain::{Event, EventKind, MessageId, Platform};
use syon_storage_credentials::load_giphy_config;
use tokio::{
    runtime::Handle,
    sync::{broadcast, watch},
    task::JoinHandle,
};

const COMMAND: &str = "gif";
const MAX_QUERY_CHARS: usize = 50;
/// Con esta espera se hacen como mucho 90 búsquedas por hora; una clave beta admite 100.
const GLOBAL_COOLDOWN: Duration = Duration::from_secs(40);
const USER_COOLDOWN: Duration = Duration::from_secs(120);
/// GIF pendientes de leer por quien está suscrito.
const QUEUE: usize = 16;

/// Un GIF listo para mostrarse bajo el mensaje que lo pidió.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatGif {
    /// Plataforma del mensaje.
    pub platform: Platform,
    /// Mensaje que lo pidió.
    pub message_id: MessageId,
    /// Archivo del GIF en la caché.
    pub path: PathBuf,
}

/// Una petición válida de `!gif`.
#[derive(Debug, PartialEq, Eq)]
struct Request {
    platform: Platform,
    message_id: MessageId,
    user: String,
    query: String,
}

/// Esperas del comando: una global, por la cuota de GIPHY, y otra por usuario.
#[derive(Default)]
struct Cooldowns {
    last: Option<Instant>,
    users: HashMap<String, Instant>,
}

impl Cooldowns {
    fn admit(&mut self, user: &str, now: Instant) -> bool {
        self.users
            .retain(|_, at| now.duration_since(*at) < USER_COOLDOWN);
        let waiting = self
            .last
            .is_some_and(|at| now.duration_since(at) < GLOBAL_COOLDOWN);
        if waiting || self.users.contains_key(user) {
            return false;
        }
        self.last = Some(now);
        self.users.insert(user.to_owned(), now);
        true
    }
}

/// El servicio de `!gif`. Al soltarlo deja de escuchar.
pub(crate) struct GifService {
    sender: broadcast::Sender<ChatGif>,
    task: JoinHandle<()>,
}

impl GifService {
    /// Arranca si hay clave en `giphy.toml`. Sin ella no escucha el chat ni hace peticiones; los cambios del
    /// archivo se leen al reiniciar.
    pub(crate) fn start(
        runtime: &Handle,
        bus: &EventBus,
        paths: &AppPaths,
        chat: watch::Receiver<ChatSettings>,
    ) -> Option<Self> {
        let config = match load_giphy_config(&paths.giphy_file()) {
            Ok(config) => config?,
            Err(reason) => {
                log::warn!("gif: {reason}");
                return None;
            }
        };
        let search =
            match HttpGifSearch::new(paths.cache_dir(), config.api_key.clone(), config.rating) {
                Ok(search) => Arc::new(search) as Arc<dyn GifSearch>,
                Err(_) => {
                    log::warn!("gif: no se pudo crear el cliente HTTP");
                    return None;
                }
            };
        let (sender, _) = broadcast::channel(QUEUE);
        let output = sender.clone();
        let mut receiver = bus.subscribe("gif_chat", 256);
        let spawner = runtime.clone();
        let task = runtime.spawn(async move {
            let mut cooldowns = Cooldowns::default();
            while let Some(event) = receiver.recv().await {
                let request = {
                    let chat = chat.borrow();
                    gif_request(&config, &chat, &event)
                };
                let Some(request) = request else {
                    continue;
                };
                if !cooldowns.admit(&request.user, Instant::now()) {
                    log::debug!("gif: petición descartada por la espera");
                    continue;
                }
                let (search, output) = (Arc::clone(&search), output.clone());
                spawner.spawn(async move {
                    match search.fetch(&request.query).await {
                        // Sin nadie suscrito el envío falla y no hay nada que hacer.
                        Ok(path) => {
                            let _ = output.send(ChatGif {
                                platform: request.platform,
                                message_id: request.message_id,
                                path,
                            });
                        }
                        Err(error) => log::warn!("gif: {error}"),
                    }
                });
            }
        });
        log::info!("gif: comando !gif activado");
        Some(Self { sender, task })
    }

    pub(crate) fn subscribe(&self) -> broadcast::Receiver<ChatGif> {
        self.sender.subscribe()
    }
}

impl Drop for GifService {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn gif_request(config: &GifConfig, chat: &ChatSettings, event: &Event) -> Option<Request> {
    let EventKind::Chat(message) = &event.kind else {
        return None;
    };
    if message.is_self != Some(false)
        || filtered(chat, message)
        || !authorized(config.minimum_role, message.roles)
    {
        return None;
    }
    let author = message.author_id.as_deref()?;
    let (name, args) = parse_command(&chat.prefix, &message.text)?;
    let query: String = args.trim().chars().take(MAX_QUERY_CHARS).collect();
    if !name.eq_ignore_ascii_case(COMMAND) || query.is_empty() {
        return None;
    }
    Some(Request {
        platform: event.platform,
        message_id: message.id.clone(),
        user: format!("{:?}:{author}", event.platform),
        query,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respeta_la_espera_global_y_la_de_cada_usuario() {
        let mut cooldowns = Cooldowns::default();
        let start = Instant::now();
        assert!(cooldowns.admit("ana", start));
        assert!(!cooldowns.admit("luis", start + Duration::from_secs(39)));
        assert!(cooldowns.admit("luis", start + Duration::from_secs(40)));
        assert!(!cooldowns.admit("ana", start + Duration::from_secs(100)));
        assert!(cooldowns.admit("ana", start + Duration::from_secs(120)));
    }
}
