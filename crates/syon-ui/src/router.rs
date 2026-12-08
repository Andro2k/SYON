//! Destinos de la interfaz: qué pantalla se ve en el área de contenido. Es lógica pura, sin GPUI, para poder probarla.

use rust_i18n::t;

/// Pantalla que se muestra a la derecha de la barra lateral.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Destination {
    /// Chat unificado.
    Chat,
    /// Plataformas conectadas y sus cuentas.
    Connections,
    /// Comandos de chat.
    Commands,
    /// Recompensas del canal.
    Rewards,
    /// Música: cola, playlists y volumen.
    Music,
    /// Voz (TTS).
    Voice,
    /// Webhooks salientes.
    Webhooks,
    /// Direcciones de los overlays para OBS.
    Overlays,
    /// Ajustes de la aplicación.
    Settings,
}

impl Destination {
    /// Pantallas del grupo «En directo» de la barra lateral, en orden.
    pub(crate) const LIVE: [Self; 2] = [Self::Chat, Self::Connections];
    /// Pantallas del grupo «Contenido», en orden.
    pub(crate) const CONTENT: [Self; 6] = [
        Self::Commands,
        Self::Rewards,
        Self::Music,
        Self::Voice,
        Self::Webhooks,
        Self::Overlays,
    ];

    /// Título de la pantalla, también etiqueta de la barra lateral.
    pub(crate) fn title(self) -> String {
        let text = match self {
            Self::Chat => t!("nav.chat"),
            Self::Connections => t!("nav.connections"),
            Self::Commands => t!("nav.commands"),
            Self::Rewards => t!("nav.rewards"),
            Self::Music => t!("nav.music"),
            Self::Voice => t!("nav.voice"),
            Self::Webhooks => t!("nav.webhooks"),
            Self::Overlays => t!("nav.overlays"),
            Self::Settings => t!("nav.settings"),
        };
        text.into_owned()
    }

    /// Nombre del grupo de la barra lateral al que pertenece, para la miga de pan.
    pub(crate) fn group(self) -> String {
        let text = match self {
            Self::Chat | Self::Connections => t!("group.live"),
            Self::Commands
            | Self::Rewards
            | Self::Music
            | Self::Voice
            | Self::Webhooks
            | Self::Overlays => {
                t!("group.content")
            }
            Self::Settings => t!("group.app"),
        };
        text.into_owned()
    }

    /// Qué hará la pantalla cuando esté hecha; se muestra mientras es un esqueleto.
    pub(crate) fn blurb(self) -> String {
        let text = match self {
            Self::Chat => t!("blurb.chat"),
            Self::Connections => t!("blurb.connections"),
            Self::Commands => t!("blurb.commands"),
            Self::Rewards => t!("blurb.rewards"),
            Self::Music => t!("blurb.music"),
            Self::Voice => t!("blurb.voice"),
            Self::Webhooks => t!("blurb.webhooks"),
            Self::Overlays => t!("blurb.overlays"),
            Self::Settings => t!("blurb.settings"),
        };
        text.into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const APP: [Destination; 1] = [Destination::Settings];

    fn all() -> Vec<Destination> {
        Destination::LIVE
            .into_iter()
            .chain(Destination::CONTENT)
            .chain(APP)
            .collect()
    }

    #[test]
    fn cada_destino_aparece_una_sola_vez_en_la_barra_lateral() {
        let all = all();
        assert_eq!(all.len(), 9);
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
        assert_eq!(titles.len(), 9);
        assert!(titles.iter().all(|title| !title.is_empty()));
        assert!(all().into_iter().all(|d| !d.blurb().is_empty()));
    }
}
