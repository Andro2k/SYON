//! Comando `!gif` ([diseño 017](../../../docs/designs/017-gifs-de-giphy-en-el-chat.md)): escucha el chat, aplica
//! filtros, rol y esperas, y anuncia el GIF cuando llega. La red va en su propia tarea, así que el bus no espera.

use crate::{
    EventBus,
    builtin::{invokes, permits},
    commands::{filtered, may_give_commands, parse_command},
};
use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use syon_app::{
    BuiltinCommand, ChatSettings, GifConfig, GifSearch, MinimumChatRole, giphy_link_id,
};
use syon_assets_http::HttpGifSearch;
use syon_domain::{Event, EventKind, MessageId, Platform};
use tokio::{
    runtime::Handle,
    sync::{broadcast, watch},
    task::JoinHandle,
};

const COMMAND: &str = "gif";
const MAX_QUERY_CHARS: usize = 50;
/// Búsquedas por hora como máximo; una clave beta de GIPHY admite 100.
const HOURLY_LIMIT: usize = 90;
const HOUR: Duration = Duration::from_secs(3600);
/// Separación mínima entre dos GIF, para que no tapen el chat.
const GLOBAL_COOLDOWN: Duration = Duration::from_secs(3);
const USER_COOLDOWN: Duration = Duration::from_secs(10);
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
    /// Espera de este usuario hasta su siguiente GIF.
    cooldown: Duration,
}

/// Límites del comando: la cuota por hora de GIPHY y una espera corta, global y por usuario.
#[derive(Default)]
struct Cooldowns {
    /// Cuándo se admitió cada petición de la última hora, de la más antigua a la más reciente.
    recent: VecDeque<Instant>,
    users: HashMap<String, Instant>,
}

impl Cooldowns {
    fn admit(&mut self, user: &str, now: Instant, user_cooldown: Duration) -> bool {
        self.users
            .retain(|_, at| now.duration_since(*at) < user_cooldown);
        while self
            .recent
            .front()
            .is_some_and(|at| now.duration_since(*at) >= HOUR)
        {
            self.recent.pop_front();
        }
        let waiting = self
            .recent
            .back()
            .is_some_and(|at| now.duration_since(*at) < GLOBAL_COOLDOWN);
        if waiting || self.recent.len() >= HOURLY_LIMIT || self.users.contains_key(user) {
            return false;
        }
        self.recent.push_back(now);
        self.users.insert(user.to_owned(), now);
        true
    }
}

/// El servicio de `!gif`. Al soltarlo deja de escuchar.
pub(crate) struct GifService {
    sender: broadcast::Sender<ChatGif>,
    task: JoinHandle<()>,
    minimum_role: MinimumChatRole,
}

impl GifService {
    /// Empieza a escuchar el chat. Devuelve `None` si no se pudo crear el cliente HTTP.
    pub(crate) fn start(
        runtime: &Handle,
        bus: &EventBus,
        cache_dir: &Path,
        config: GifConfig,
        chat: watch::Receiver<ChatSettings>,
    ) -> Option<Self> {
        let Ok(search) = HttpGifSearch::new(cache_dir, config.api_key.clone(), config.rating)
        else {
            log::warn!("gif: no se pudo crear el cliente HTTP");
            return None;
        };
        let search: Arc<dyn GifSearch> = Arc::new(search);
        let (sender, _) = broadcast::channel(QUEUE);
        let minimum_role = config.minimum_role;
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
                if !cooldowns.admit(&request.user, Instant::now(), request.cooldown) {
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
        Some(Self {
            sender,
            task,
            minimum_role,
        })
    }

    pub(crate) fn minimum_role(&self) -> MinimumChatRole {
        self.minimum_role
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

/// Lo que se pide tras `!gif`: un enlace de GIPHY entero o un texto de búsqueda recortado. Un enlace a otro sitio
/// no se busca.
fn command_query(args: &str) -> Option<String> {
    if giphy_link_id(args).is_some() {
        return Some(args.to_owned());
    }
    if args.is_empty() || args.contains("://") {
        return None;
    }
    Some(args.chars().take(MAX_QUERY_CHARS).collect())
}

fn gif_request(config: &GifConfig, chat: &ChatSettings, event: &Event) -> Option<Request> {
    let EventKind::Chat(message) = &event.kind else {
        return None;
    };
    let gif = BuiltinCommand::Gif;
    // Un enlace de GIPHY suelto vale como `!gif <enlace>`. El streamer puede pegarlo: SYON solo lo muestra.
    let text = message.text.trim();
    let bare_link = giphy_link_id(text).is_some();
    let own_link = bare_link && message.is_self == Some(true);
    if !(may_give_commands(message, &chat.prefix) || own_link)
        || filtered(chat, message)
        || !permits(chat, gif, event.platform, message, config.minimum_role)
    {
        return None;
    }
    let author = message.author_id.as_deref()?;
    let query = if bare_link {
        text.to_owned()
    } else {
        let (name, args) = parse_command(&chat.prefix, &message.text)?;
        if !invokes(chat, gif, COMMAND, name) {
            return None;
        }
        command_query(args.trim())?
    };
    Some(Request {
        platform: event.platform,
        message_id: message.id.clone(),
        user: format!("{:?}:{author}", event.platform),
        query,
        cooldown: chat.builtins.get(&gif).map_or(USER_COOLDOWN, |rule| {
            Duration::from_secs(rule.cooldown_seconds)
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_usuario_puede_volver_a_pedir_tras_la_espera_corta() {
        let mut cooldowns = Cooldowns::default();
        let start = Instant::now();
        assert!(cooldowns.admit("ana", start, USER_COOLDOWN));
        assert!(!cooldowns.admit("luis", start + Duration::from_secs(2), USER_COOLDOWN));
        assert!(cooldowns.admit("luis", start + Duration::from_secs(3), USER_COOLDOWN));
        assert!(!cooldowns.admit("ana", start + Duration::from_secs(9), USER_COOLDOWN));
        assert!(cooldowns.admit("ana", start + Duration::from_secs(10), USER_COOLDOWN));
    }

    #[test]
    fn no_pasa_de_la_cuota_por_hora() {
        let mut cooldowns = Cooldowns::default();
        let start = Instant::now();
        for turn in 0..90 {
            let now = start + USER_COOLDOWN * turn;
            assert!(cooldowns.admit("ana", now, USER_COOLDOWN));
        }
        assert!(!cooldowns.admit("ana", start + Duration::from_secs(1000), USER_COOLDOWN));
        assert!(cooldowns.admit("ana", start + HOUR, USER_COOLDOWN));
    }
}
