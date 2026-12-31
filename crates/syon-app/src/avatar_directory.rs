//! Puerto que averigua la dirección del avatar de unos usuarios en la API de su plataforma. El mensaje de chat no la
//! trae (el feed de Kick y EventSub de Twitch no la mandan), así que se pregunta aparte, por lotes y con la sesión que
//! ya tiene el adaptador. Después el engine baja la imagen y la guarda en el [`AvatarStore`](crate::AvatarStore)
//! ([ADR-0043](../../../docs/adr/0043-avatares-de-usuarios-en-sqlite.md)).

use std::{error::Error, fmt, future::Future, pin::Pin};
use syon_domain::Platform;

/// Usuarios máximos por consulta. Las dos API admiten al menos 50 identificadores en una petición.
pub const MAX_LOOKUP_BATCH: usize = 50;

/// Dirección del avatar de un usuario, tal como la dio la plataforma.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvatarUrl {
    /// Identificador del usuario en su plataforma.
    pub user_id: String,
    /// Dirección de la imagen.
    pub url: String,
}

/// Motivo por el que no se pudo preguntar por los avatares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AvatarLookupError {
    /// La plataforma no está activa o no tiene sesión iniciada (`syon login <plataforma>`).
    NotAvailable,
    /// La plataforma rechazó la consulta o falló la red. Sin tokens ni secretos.
    Failed(String),
}

impl fmt::Display for AvatarLookupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAvailable => f.write_str(
                "la plataforma no está activa o no tiene sesión iniciada (`syon login`)",
            ),
            Self::Failed(detail) => write!(f, "no se pudieron consultar los avatares: {detail}"),
        }
    }
}

impl Error for AvatarLookupError {}

/// Futuro en caja que devuelve [`AvatarDirectory::lookup`] para que el trait sea un objeto.
pub type AvatarLookupFuture<'a> =
    Pin<Box<dyn Future<Output = Result<Vec<AvatarUrl>, AvatarLookupError>> + Send + 'a>>;

/// Puerto de consulta de avatares de una plataforma.
pub trait AvatarDirectory: Send + Sync {
    /// Plataforma a la que consulta.
    fn platform(&self) -> Platform;

    /// Pregunta por los avatares de `user_ids` (como mucho [`MAX_LOOKUP_BATCH`]; si hay más, el adaptador atiende solo
    /// los primeros). Devuelve solo los usuarios con avatar y con una dirección de confianza
    /// ([`is_trusted_avatar_url`]): un usuario sin foto, desconocido o con una dirección rara no aparece.
    fn lookup<'a>(&'a self, user_ids: &'a [String]) -> AvatarLookupFuture<'a>;
}

/// `true` si `url` es una dirección `https` de un servidor de imágenes de `platform`: sin usuario ni puerto, y con un
/// dominio que es el de la plataforma o uno de sus subdominios. Es lo único que se descarga como avatar.
#[must_use]
pub fn is_trusted_avatar_url(platform: Platform, url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = &rest[..authority_end];
    let plain = !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.');
    if !plain || url.chars().any(|c| c.is_whitespace() || c == '\\') {
        return false;
    }
    let host = host.to_ascii_lowercase();
    let domain = match platform {
        Platform::Kick => "kick.com",
        Platform::Twitch => "jtvnw.net",
        Platform::YouTube => "ggpht.com",
    };
    host == domain
        || host
            .strip_suffix(domain)
            .is_some_and(|prefix| prefix.ends_with('.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acepta_las_direcciones_de_los_servidores_de_imagenes() {
        assert!(is_trusted_avatar_url(
            Platform::Kick,
            "https://files.kick.com/images/user/1/profile_image/a.webp"
        ));
        assert!(is_trusted_avatar_url(
            Platform::Kick,
            "https://kick.com/a.png"
        ));
        assert!(is_trusted_avatar_url(
            Platform::Twitch,
            "https://static-cdn.jtvnw.net/jtv_user_pictures/x-profile_image-300x300.png"
        ));
        assert!(is_trusted_avatar_url(
            Platform::Twitch,
            "https://STATIC-CDN.JTVNW.NET/a.png"
        ));
    }

    #[test]
    fn rechaza_lo_que_no_es_https_o_no_es_de_la_plataforma() {
        let kick = [
            "http://files.kick.com/a.png",
            "https://kick.com.evil.com/a.png",
            "https://evilkick.com/a.png",
            "https://evil.com/.kick.com",
            "https://evil.com/?x=files.kick.com",
            "https://user@files.kick.com/a.png",
            "https://files.kick.com:8443/a.png",
            "https://files.kick.com\\@evil.com/a.png",
            "https://files.kick.com /a.png",
            "https://static-cdn.jtvnw.net/a.png",
            "https:///a.png",
            "//files.kick.com/a.png",
            "",
        ];
        for url in kick {
            assert!(!is_trusted_avatar_url(Platform::Kick, url), "{url:?}");
        }
        assert!(!is_trusted_avatar_url(
            Platform::Twitch,
            "https://files.kick.com/a.png"
        ));
        assert!(!is_trusted_avatar_url(
            Platform::Twitch,
            "https://jtvnw.net.evil.com/a.png"
        ));
    }
}
