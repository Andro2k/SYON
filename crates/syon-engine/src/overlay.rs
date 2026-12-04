//! El servidor de overlays dentro del engine: lo arranca si los ajustes lo piden, le da su token y el
//! consumidor del chat, y puentea las alertas de recompensas hacia él (diseño 009, secciones 5 y 8).

use crate::{
    AppPaths, ChatHandle, EventBus, load_or_create_overlay_token, overlay_chat::OverlayChatService,
    widgets::WidgetService,
};
use std::{net::SocketAddr, sync::Arc};
use syon_app::{AlertOverlay, OverlayError, OverlayEvent, OverlayPublisher, RewardAlert, Settings};
use syon_overlay_http::OverlayServer;
use syon_storage_sqlite::SqliteWidgetStateStore;
use tokio::runtime::Handle;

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
        );
        let widgets = WidgetService::start(
            runtime,
            bus,
            server.publisher(),
            Arc::new(SqliteWidgetStateStore::new(
                paths.widgets_file(),
                settings.overlay.widgets.chatters.retained_days,
            )),
            chat_handle,
            settings,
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
