//! El servidor de overlays dentro del engine: lo arranca si los ajustes lo piden, le da su token y el
//! consumidor del chat, y puentea las alertas de recompensas hacia él (diseño 009, secciones 5 y 8).

use crate::{
    AppPaths, ChatHandle, EventBus, OverlayTokenFileError,
    avatars::AvatarService,
    load_or_create_overlay_token,
    overlay_chat::OverlayChatService,
    settings_loading::read_settings,
    widgets::{WidgetChannels, WidgetService},
};
use std::{net::SocketAddr, sync::Arc};
use syon_app::{
    AlertOverlay, OverlayError, OverlayEvent, OverlayPublisher, RewardAlert, Settings, Widget,
};
use syon_overlay_http::OverlayServer;
use syon_storage_sqlite::SqliteWidgetStateStore;
use syon_storage_toml::TomlSettingsStore;
use tokio::runtime::Handle;

/// Una página de overlay lista para pegar en OBS como fuente de navegador.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayPage {
    /// Ruta sin barra inicial: `rewards`, `chat`, `music` o `widgets/<nombre>`.
    pub route: String,
    /// Dirección completa, **con el token**. No se escribe en el registro ni en la consola de `run`.
    pub url: String,
}

/// Las direcciones de las catorce páginas de overlay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayUrls {
    /// Valor de `[overlay] enabled`: si es falso, `syon run` no arranca el servidor.
    pub enabled: bool,
    /// Las páginas, en el orden del diseño 009: recompensas, chat, música y los once widgets.
    pub pages: Vec<OverlayPage>,
}

/// Arma las direcciones de las páginas con el puerto de `settings.toml` y el token guardado (lo crea si
/// no existe). No arranca el engine ni abre el puerto, así que sirve con `syon run` apagado. Un
/// `settings.toml` ilegible o con valores inválidos usa los valores por defecto, como en el arranque.
pub fn overlay_urls(paths: &AppPaths) -> Result<OverlayUrls, OverlayTokenFileError> {
    let settings = read_settings(&TomlSettingsStore::new(paths.settings_file())).settings;
    let token = load_or_create_overlay_token(paths, false)?;
    let routes = ["rewards", "chat", "music"]
        .map(str::to_owned)
        .into_iter()
        .chain(Widget::ALL.iter().map(|w| format!("widgets/{}", w.slug())));
    let pages = routes
        .map(|route| OverlayPage {
            url: format!(
                "http://127.0.0.1:{}/{route}?token={}",
                settings.overlay.port,
                token.expose_secret()
            ),
            route,
        })
        .collect();
    Ok(OverlayUrls {
        enabled: settings.overlay.enabled,
        pages,
    })
}

/// Lleva las alertas de recompensas al servidor de overlays. Que no haya ninguna pantalla conectada
/// (OBS cerrado) no es un fallo: la alerta se pierde, como ocurre con cualquier fuente de navegador cerrada.
pub(crate) struct OverlayAlerts(pub(crate) Arc<dyn OverlayPublisher>);

impl AlertOverlay for OverlayAlerts {
    fn show(&self, alert: &RewardAlert) -> Result<(), OverlayError> {
        let screens = self.0.publish(OverlayEvent::Reward(alert.clone()))?;
        if screens == 0 {
            log::info!(
                "overlay: la alerta de {:?} no llegó a ninguna pantalla conectada",
                alert.title
            );
        }
        Ok(())
    }
}

/// El servidor de overlays y los consumidores que lo alimentan. Al soltarlo se detienen las tareas del
/// chat y del servidor, y con ellas todas sus conexiones: no queda ninguna tarea suelta.
pub(crate) struct OverlayRuntime {
    // Primero los consumidores y después el servidor, que es lo que escriben.
    _chat: OverlayChatService,
    _widgets: WidgetService,
    server: OverlayServer,
}

impl OverlayRuntime {
    /// Arranca el servidor si `[overlay] enabled` es verdadero. Nada de esto hace fallar el arranque del
    /// engine: un puerto ocupado o un token ilegible se avisan en el registro y el engine sigue sin
    /// overlay, con las plataformas funcionando. El token nunca se escribe en el registro.
    pub(crate) fn start(
        runtime: &Handle,
        bus: &EventBus,
        paths: &AppPaths,
        settings: &Settings,
        chat_handle: ChatHandle,
        channels: WidgetChannels,
        avatars: AvatarService,
    ) -> Option<Self> {
        if !settings.overlay.enabled {
            log::info!("engine: overlay desactivado en los ajustes");
            return None;
        }
        let token = match load_or_create_overlay_token(paths, false) {
            Ok(token) => token,
            Err(error) => {
                log::warn!("engine: el overlay no arrancó: {error}");
                return None;
            }
        };
        // El puerto se abre antes de seguir: un conflicto se avisa aquí y no mata ninguna tarea después.
        let server = match OverlayServer::bind(runtime, settings.overlay.port, token) {
            Ok(server) => server,
            Err(error) => {
                log::warn!("engine: el overlay no arrancó: {error}");
                return None;
            }
        };
        log::info!(
            "engine: overlay en http://{} (la dirección completa de cada página, con su token, la da `syon overlay urls`)",
            server.local_addr()
        );
        let chat = OverlayChatService::start(
            runtime,
            bus,
            server.publisher(),
            settings.chat.prefix.clone(),
            avatars,
        );
        // El servidor guarda estos ajustes y se los da a cada pantalla que se conecta.
        let _ = server
            .publisher()
            .publish(OverlayEvent::ChatConfig(settings.overlay.chat.clone()));
        let _ = server
            .publisher()
            .publish(OverlayEvent::MusicConfig(settings.overlay.music));
        let _ = server
            .publisher()
            .publish(OverlayEvent::WidgetLook(settings.overlay.appearance));
        let widgets = WidgetService::start(
            runtime,
            bus,
            server.publisher(),
            Arc::new(SqliteWidgetStateStore::new(
                paths.database_file(),
                settings.overlay.widgets.chatters.retained_days,
            )),
            chat_handle,
            settings,
            channels,
        );
        Some(Self {
            _chat: chat,
            _widgets: widgets,
            server,
        })
    }

    /// Publicador hacia las pantallas.
    pub(crate) fn publisher(&self) -> Arc<dyn OverlayPublisher> {
        self.server.publisher()
    }

    /// Dirección en la que escucha.
    pub(crate) fn local_addr(&self) -> SocketAddr {
        self.server.local_addr()
    }

    /// Pantallas conectadas ahora mismo.
    pub(crate) fn connections(&self) -> usize {
        self.server.connections()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::PathBuf};

    /// Raíz temporal que se borra al soltarla.
    struct TempRoot(PathBuf);

    impl TempRoot {
        fn new(name: &str) -> Self {
            Self(
                std::env::temp_dir()
                    .join(format!("syon-overlay-urls-{}-{name}", std::process::id())),
            )
        }
    }

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn urls_list_the_fourteen_pages_with_the_saved_token_and_the_default_port() {
        let root = TempRoot::new("defaults");
        let paths = AppPaths::under(&root.0);
        let urls = overlay_urls(&paths).unwrap();
        let token = syon_storage_credentials::TomlCredentialStore::new(paths.credentials_file())
            .overlay_token()
            .unwrap()
            .unwrap();

        assert!(urls.enabled);
        let routes: Vec<&str> = urls.pages.iter().map(|p| p.route.as_str()).collect();
        assert_eq!(
            routes,
            [
                "rewards",
                "chat",
                "music",
                "widgets/shoutout",
                "widgets/emote-combo",
                "widgets/poll",
                "widgets/deaths",
                "widgets/score",
                "widgets/pinned",
                "widgets/chatters",
                "widgets/clock",
                "widgets/timer",
                "widgets/stopwatch",
                "widgets/emote-explosion",
            ]
        );
        assert_eq!(
            urls.pages[3].url,
            format!("http://127.0.0.1:8090/widgets/shoutout?token={token}")
        );
        // Pedirlas dos veces no cambia el token.
        assert_eq!(overlay_urls(&paths).unwrap(), urls);
    }

    #[test]
    fn urls_follow_the_configured_port_and_the_enabled_flag() {
        let root = TempRoot::new("port");
        let paths = AppPaths::under(&root.0);
        fs::create_dir_all(paths.settings_file().parent().unwrap()).unwrap();
        fs::write(
            paths.settings_file(),
            "schema_version = 1\n[overlay]\nenabled = false\nport = 9123\n",
        )
        .unwrap();
        let urls = overlay_urls(&paths).unwrap();
        assert!(!urls.enabled);
        assert!(
            urls.pages[0]
                .url
                .starts_with("http://127.0.0.1:9123/rewards?token=")
        );
    }
}
