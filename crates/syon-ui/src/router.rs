//! Destinos de la interfaz: qué pantalla se ve en el área de contenido. Es lógica pura, sin GPUI, para poder probarla.

/// Pantalla que se muestra a la derecha de la barra lateral.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Destination {
    /// Chat unificado.
    Chat,
    /// Plataformas conectadas y sus cuentas.
    Connections,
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
    pub(crate) const CONTENT: [Self; 5] = [
        Self::Rewards,
        Self::Music,
        Self::Voice,
        Self::Webhooks,
        Self::Overlays,
    ];
    /// Pantallas del grupo «Aplicación», en orden.
    pub(crate) const APP: [Self; 1] = [Self::Settings];

    /// Título de la pantalla, también etiqueta de la barra lateral.
    pub(crate) const fn title(self) -> &'static str {
        match self {
            Self::Chat => "Chat",
            Self::Connections => "Conexiones",
            Self::Rewards => "Recompensas",
            Self::Music => "Música",
            Self::Voice => "Voz",
            Self::Webhooks => "Webhooks",
            Self::Overlays => "Overlays",
            Self::Settings => "Ajustes",
        }
    }

    /// Nombre del grupo de la barra lateral al que pertenece, para la miga de pan.
    pub(crate) const fn group(self) -> &'static str {
        match self {
            Self::Chat | Self::Connections => "En directo",
            Self::Rewards | Self::Music | Self::Voice | Self::Webhooks | Self::Overlays => {
                "Contenido"
            }
            Self::Settings => "Aplicación",
        }
    }

    /// Qué hará la pantalla cuando esté hecha; se muestra mientras es un esqueleto.
    pub(crate) const fn blurb(self) -> &'static str {
        match self {
            Self::Chat => "Chat unificado de Kick y Twitch con filtro por plataforma.",
            Self::Connections => "Inicio de sesión y estado de cada plataforma.",
            Self::Rewards => "Recompensas de cada plataforma con su medio y su número.",
            Self::Music => "Cola, playlists y volumen.",
            Self::Voice => "Motor de voz, voces y prueba de síntesis.",
            Self::Webhooks => "Destinos, prueba y estadísticas de los webhooks.",
            Self::Overlays => "Direcciones con token para OBS, copiar y estado.",
            Self::Settings => "Ajustes del canal, del chat, del registro y de la interfaz.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn all() -> Vec<Destination> {
        Destination::LIVE
            .into_iter()
            .chain(Destination::CONTENT)
            .chain(Destination::APP)
            .collect()
    }

    #[test]
    fn cada_destino_aparece_una_sola_vez_en_la_barra_lateral() {
        let all = all();
        assert_eq!(all.len(), 8);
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
        assert!(Destination::APP.iter().all(|d| d.group() == "Aplicación"));
    }

    #[test]
    fn los_titulos_son_distintos_y_no_estan_vacios() {
        let titles: HashSet<_> = all().into_iter().map(Destination::title).collect();
        assert_eq!(titles.len(), 8);
        assert!(titles.iter().all(|title| !title.is_empty()));
        assert!(all().into_iter().all(|d| !d.blurb().is_empty()));
    }
}
