use std::{error::Error, fmt};
use syon_app::KickSettings;
use syon_domain::Platform;
use syon_platform_kick::KickChannel;
use syon_platform_twitch as twitch;

/// Los permisos de la cuenta que SYON pide al iniciar sesión en `platform`, tal como los llama la plataforma. La
/// interfaz los explica a la persona antes de pedirle que autorice (ADR-0045).
pub const fn required_scopes(platform: Platform) -> &'static [&'static str] {
    match platform {
        Platform::Kick => &syon_platform_kick::DEFAULT_SCOPES,
        Platform::Twitch => &twitch::DEFAULT_SCOPES,
        // YouTube se lee sin cuenta (ADR-0060).
        Platform::YouTube => &[],
    }
}

/// Resultado de arrancar una plataforma activada en los ajustes (diseño 003, sección 5).
#[derive(Debug)]
pub struct PlatformStart {
    /// Plataforma que se intentó arrancar.
    pub platform: Platform,
    /// `Ok` si el conector quedó registrado y en marcha; si no, por qué no arrancó.
    pub outcome: Result<(), PlatformStartError>,
    /// Limitaciones de una plataforma que sí arrancó. Vacío si no arrancó o si arrancó completa.
    pub warnings: Vec<PlatformStartWarning>,
}

/// Una limitación de una plataforma que arrancó. No impide escuchar, pero la persona debe saberla.
#[derive(Debug, PartialEq, Eq)]
pub enum PlatformStartWarning {
    /// Esta compilación no tiene las credenciales de la aplicación y la plataforma puede leer sin
    /// ellas (Kick): escucha de forma anónima, sin emisor de chat ni identidad propia.
    AnonymousWithoutCredentials,
}

impl fmt::Display for PlatformStartWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AnonymousWithoutCredentials => write!(
                f,
                "faltan las credenciales de la aplicación: escucha de forma anónima, sin enviar \
                 mensajes ni identificar tu cuenta, así que los comandos no responderán"
            ),
        }
    }
}

/// Por qué no arrancó una plataforma activada.
#[derive(Debug, PartialEq, Eq)]
pub enum PlatformStartError {
    /// Está activada pero los ajustes no indican qué canal escuchar.
    MissingChannel,
    /// Ya hay un conector de esta plataforma registrado.
    AlreadyRunning,
    /// Esta compilación no tiene las credenciales de la aplicación de esta plataforma.
    MissingCredentials,
    /// No se pudo dejar lista la sesión de la persona; el texto explica por qué.
    Login(String),
    /// El adaptador no pudo preparar la conexión.
    Connect(String),
}

impl fmt::Display for PlatformStartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingChannel => write!(f, "está activada pero falta el canal en los ajustes"),
            Self::AlreadyRunning => write!(f, "ya estaba en marcha"),
            Self::MissingCredentials => {
                write!(
                    f,
                    "faltan las credenciales de la aplicación para esta plataforma"
                )
            }
            Self::Login(detail) => write!(f, "no se pudo iniciar sesión: {detail}"),
            Self::Connect(detail) => write!(f, "{detail}"),
        }
    }
}

impl Error for PlatformStartError {}

/// Resultado de preparar el catálogo de recompensas de una plataforma sin arrancar su conector
/// (`Engine::start_reward_catalogs`).
#[derive(Debug, PartialEq, Eq)]
pub struct CatalogStart {
    /// Plataforma que se intentó preparar.
    pub platform: Platform,
    /// `Ok` si el catálogo quedó registrado; si no, por qué no.
    pub outcome: Result<(), CatalogStartError>,
}

/// Por qué no se pudo preparar el catálogo de recompensas de una plataforma.
#[derive(Debug, PartialEq, Eq)]
pub enum CatalogStartError {
    /// Esta compilación no tiene las credenciales de la aplicación de esta plataforma.
    MissingCredentials,
    /// No hay una sesión guardada con todos los permisos, o no se pudo renovar. Este camino nunca abre el
    /// navegador: la persona debe iniciar sesión antes.
    NoSession,
    /// No se pudo recuperar la sesión o preparar el cliente; el texto explica por qué y no lleva secretos.
    Failed(String),
}

impl fmt::Display for CatalogStartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingCredentials => write!(
                f,
                "faltan las credenciales de la aplicación para esta plataforma"
            ),
            Self::NoSession => write!(
                f,
                "no hay una sesión guardada con todos los permisos (o no se pudo renovar)"
            ),
            Self::Failed(detail) => write!(f, "{detail}"),
        }
    }
}

impl Error for CatalogStartError {}

/// Guarda en los ajustes de Kick el canal de la cuenta que inició sesión (el `slug` de
/// `GET /channels`). Los ids de la conexión, `channel_id` y `chatroom_id`, son los que da
/// `kick.com/api/v2/channels/<slug>` y con los que el conector se suscribe a `channel.{id}` y
/// `chatrooms.{chatroom_id}.v2`: no son el `broadcaster_user_id` de la API oficial, que sirve para
/// enviar mensajes y que el emisor resuelve por su cuenta. Por eso no se tocan, salvo que el canal
/// cambie: los del anterior ya no valen y el conector los vuelve a consultar.
pub(crate) fn apply_kick_identity(
    settings: &mut KickSettings,
    slug: &str,
    ids: Option<syon_platform_kick::KickChannelIds>,
) {
    if settings.channel != slug {
        slug.clone_into(&mut settings.channel);
        settings.channel_id = None;
        settings.chatroom_id = None;
    }
    if let Some(ids) = ids {
        settings.channel_id = Some(ids.channel_id);
        settings.chatroom_id = Some(ids.chatroom_id);
    }
}

/// Canal de Kick que indican los ajustes. Un nombre vacío o en blanco cuenta como ausente.
pub(crate) fn kick_channel(settings: &KickSettings) -> Result<KickChannel, PlatformStartError> {
    let slug = settings.channel.trim();
    if slug.is_empty() {
        return Err(PlatformStartError::MissingChannel);
    }
    let mut channel = KickChannel::new(slug);
    channel.id = settings.channel_id;
    channel.chatroom_id = settings.chatroom_id;
    Ok(channel)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(channel: &str) -> KickSettings {
        KickSettings {
            enabled: true,
            channel: channel.to_owned(),
            ..KickSettings::default()
        }
    }

    #[test]
    fn cada_plataforma_pide_permisos_sin_repetir() {
        for platform in [Platform::Kick, Platform::Twitch] {
            let scopes = required_scopes(platform);
            assert!(!scopes.is_empty(), "{platform:?}");
            let mut sorted = scopes.to_vec();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(sorted.len(), scopes.len(), "{platform:?}");
        }
    }

    #[test]
    fn sin_canal_o_con_el_canal_en_blanco_falta_el_canal() {
        for channel in ["", "   "] {
            assert_eq!(
                kick_channel(&settings(channel)),
                Err(PlatformStartError::MissingChannel)
            );
        }
    }

    #[test]
    fn el_canal_se_recorta_y_lleva_los_ids_de_los_ajustes() {
        let mut kick = settings("  mi_canal ");
        kick.channel_id = Some(1);
        kick.chatroom_id = Some(2);
        let channel = kick_channel(&kick).unwrap();
        assert_eq!(channel.slug, "mi_canal");
        assert_eq!(channel.id, Some(1));
        assert_eq!(channel.chatroom_id, Some(2));
    }

    #[test]
    fn los_mensajes_de_error_estan_en_espanol() {
        assert!(
            PlatformStartError::MissingChannel
                .to_string()
                .contains("canal")
        );
        assert!(
            PlatformStartError::MissingCredentials
                .to_string()
                .contains("credenciales")
        );
        assert!(
            PlatformStartError::Login("x".to_owned())
                .to_string()
                .contains("iniciar sesión")
        );
    }

    #[test]
    fn el_aviso_de_credenciales_esta_en_espanol_y_dice_que_los_comandos_no_responden() {
        let text = PlatformStartWarning::AnonymousWithoutCredentials.to_string();
        assert!(text.contains("credenciales"), "{text}");
        assert!(text.contains("comandos"), "{text}");
    }

    #[test]
    fn la_identidad_oauth_del_mismo_canal_conserva_los_ids_de_la_conexion() {
        let mut kick = settings("ana");
        kick.channel_id = Some(7);
        kick.chatroom_id = Some(9);
        apply_kick_identity(&mut kick, "ana", None);
        assert_eq!(kick.channel, "ana");
        assert_eq!((kick.channel_id, kick.chatroom_id), (Some(7), Some(9)));
    }

    #[test]
    fn la_identidad_oauth_de_otro_canal_borra_los_ids_del_anterior() {
        let mut kick = settings("ana");
        kick.channel_id = Some(7);
        kick.chatroom_id = Some(9);
        apply_kick_identity(&mut kick, "otra", None);
        assert_eq!(kick.channel, "otra");
        assert_eq!((kick.channel_id, kick.chatroom_id), (None, None));
    }

    #[test]
    fn la_identidad_oauth_sobre_ajustes_vacios_guarda_canal_e_ids_capturados() {
        let mut kick = settings("");
        apply_kick_identity(
            &mut kick,
            "ana",
            Some(syon_platform_kick::KickChannelIds {
                channel_id: 31201771,
                chatroom_id: 30913450,
            }),
        );
        assert_eq!(kick.channel, "ana");
        assert_eq!(
            (kick.channel_id, kick.chatroom_id),
            (Some(31201771), Some(30913450))
        );
    }

    #[test]
    fn la_identidad_propia_de_kick_empieza_desconocida_aunque_haya_channel_id() {
        let mut kick = settings("ana");
        kick.channel_id = Some(123_456);
        let channel = kick_channel(&kick).unwrap();
        assert_eq!(channel.own_user_id.get(), None);
    }
}
