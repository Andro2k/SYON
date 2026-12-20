//! Destinos de la interfaz: qué pantalla se ve en el área de contenido. Es lógica pura, sin GPUI, para poder probarla.

use crate::i18n::t;

/// Pantalla que se muestra a la derecha de la barra lateral.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Destination {
    /// Panel con el resumen de la sesión.
    Dashboard,
    /// Chat unificado.
    Chat,
    /// Comandos de chat.
    Commands,
    /// Temporizadores: mensajes que SYON manda al chat cada cierto tiempo.
    Timers,
    /// Recompensas del canal.
    Rewards,
    /// Música: cola, playlists y volumen.
    Music,
    /// Voz (TTS).
    Voice,
    /// Widgets del overlay para OBS: sugerencias, los once widgets y la configuración de cada uno.
    Widgets,
    /// Notificaciones: los avisos de esta sesión, por si no se llegaron a ver.
    Notifications,
    /// Registro de diagnóstico (`syon.log`).
    Logs,
    /// Reportes de errores y sugerencias.
    Reports,
    /// Ajustes de la aplicación.
    Settings,
}

impl Destination {
    /// Pantallas del grupo «En directo» de la barra lateral, en orden.
    pub(crate) const LIVE: [Self; 2] = [Self::Dashboard, Self::Chat];
    /// Pantallas del grupo «Contenido», en orden.
    pub(crate) const CONTENT: [Self; 6] = [
        Self::Commands,
        Self::Timers,
        Self::Rewards,
        Self::Music,
        Self::Voice,
        Self::Widgets,
    ];

    /// Título de la pantalla, también etiqueta de la barra lateral.
    pub(crate) fn title(self) -> String {
        match self {
            Self::Dashboard => t!("nav-dashboard"),
            Self::Chat => t!("nav-chat"),
            Self::Commands => t!("nav-commands"),
            Self::Timers => t!("nav-timers"),
            Self::Rewards => t!("nav-rewards"),
            Self::Music => t!("nav-music"),
            Self::Voice => t!("nav-voice"),
            Self::Widgets => t!("nav-widgets"),
            Self::Notifications => t!("nav-notifications"),
            Self::Logs => t!("nav-logs"),
            Self::Reports => t!("nav-reports"),
            Self::Settings => t!("nav-settings"),
        }
    }

    /// Nombre del grupo de la barra lateral al que pertenece, para la miga de pan.
    pub(crate) fn group(self) -> String {
        match self {
            Self::Dashboard | Self::Chat => t!("group-live"),
            Self::Commands
            | Self::Timers
            | Self::Rewards
            | Self::Music
            | Self::Voice
            | Self::Widgets => t!("group-content"),
            Self::Notifications | Self::Logs | Self::Reports | Self::Settings => {
                t!("group-app")
            }
        }
    }
}

/// Pantallas visitadas, para ir atrás y adelante. Visitar una nueva descarta las de adelante.
#[derive(Debug)]
pub(crate) struct History {
    visited: Vec<Destination>,
    position: usize,
}

/// Cuántas pantallas se recuerdan como máximo.
const HISTORY_LIMIT: usize = 50;

impl History {
    pub(crate) fn new(start: Destination) -> Self {
        Self {
            visited: vec![start],
            position: 0,
        }
    }

    /// La pantalla que se está viendo.
    pub(crate) fn current(&self) -> Destination {
        self.visited[self.position]
    }

    /// Va a `destination`; repetir la actual no añade nada.
    pub(crate) fn visit(&mut self, destination: Destination) {
        if destination == self.current() {
            return;
        }
        self.visited.truncate(self.position + 1);
        self.visited.push(destination);
        if self.visited.len() > HISTORY_LIMIT {
            self.visited.remove(0);
        }
        self.position = self.visited.len() - 1;
    }

    pub(crate) fn can_go_back(&self) -> bool {
        self.position > 0
    }

    pub(crate) fn can_go_forward(&self) -> bool {
        self.position + 1 < self.visited.len()
    }

    pub(crate) fn back(&mut self) {
        self.position = self.position.saturating_sub(1);
    }

    pub(crate) fn forward(&mut self) {
        if self.can_go_forward() {
            self.position += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const APP: [Destination; 4] = [
        Destination::Notifications,
        Destination::Logs,
        Destination::Reports,
        Destination::Settings,
    ];

    fn all() -> Vec<Destination> {
        Destination::LIVE
            .into_iter()
            .chain(Destination::CONTENT)
            .chain(APP)
            .collect()
    }

    #[test]
    fn el_historial_va_atras_y_adelante_y_una_visita_nueva_corta_lo_de_delante() {
        let mut history = History::new(Destination::Dashboard);
        history.visit(Destination::Chat);
        history.visit(Destination::Chat);
        history.visit(Destination::Music);
        history.back();
        assert_eq!(history.current(), Destination::Chat);
        assert!(history.can_go_forward());
        history.visit(Destination::Voice);
        assert!(!history.can_go_forward());
        history.back();
        history.back();
        history.back();
        assert_eq!(history.current(), Destination::Dashboard);
        assert!(!history.can_go_back());
        history.forward();
        assert_eq!(history.current(), Destination::Chat);
    }

    #[test]
    fn cada_destino_aparece_una_sola_vez_en_la_barra_lateral() {
        let all = all();
        assert_eq!(all.len(), 12);
        assert_eq!(all.iter().collect::<HashSet<_>>().len(), all.len());
    }

    #[test]
    fn cada_destino_dice_el_grupo_en_que_esta() {
        assert!(Destination::LIVE.iter().all(|d| d.group() == "En directo"));
        assert!(
            Destination::CONTENT
                .iter()
                .all(|d| d.group() == "Contenido")
        );
        assert!(APP.iter().all(|d| d.group() == "Aplicación"));
    }

    #[test]
    fn los_titulos_son_distintos_y_no_estan_vacios() {
        let titles: HashSet<_> = all().into_iter().map(Destination::title).collect();
        assert_eq!(titles.len(), 12);
        assert!(titles.iter().all(|title| !title.is_empty()));
    }
}
