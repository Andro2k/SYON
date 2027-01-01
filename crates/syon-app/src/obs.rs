//! Conexión opcional con el WebSocket de OBS (diseño 032).

use std::fmt;

/// Puerto por defecto de obs-websocket.
pub const OBS_DEFAULT_PORT: u16 = 4455;

/// Ajustes de la conexión con OBS. La contraseña es un secreto y no se muestra al depurar.
#[derive(Clone, PartialEq, Eq)]
pub struct ObsSettings {
    /// Si SYON debe conectarse a OBS.
    pub enabled: bool,
    /// Puerto local del servidor WebSocket de OBS.
    pub port: u16,
    /// Contraseña del servidor; vacía si OBS no pide autenticación.
    pub password: String,
}

impl Default for ObsSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            port: OBS_DEFAULT_PORT,
            password: String::new(),
        }
    }
}

impl fmt::Debug for ObsSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ObsSettings")
            .field("enabled", &self.enabled)
            .field("port", &self.port)
            .finish_non_exhaustive()
    }
}

/// Cómo va la conexión con OBS.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ObsStatus {
    /// Desactivada, o sin servidor de overlays que recargar.
    #[default]
    Off,
    /// OBS todavía no responde.
    Waiting,
    /// OBS rechazó la contraseña.
    BadPassword,
    /// Conectada; cuántas fuentes de SYON se recargaron.
    Connected {
        /// Fuentes de navegador de SYON recargadas al conectar.
        refreshed: usize,
    },
}
