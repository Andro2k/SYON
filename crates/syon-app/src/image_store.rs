//! Puerto del almacén de imágenes de emotes. El adaptador baja la imagen del CDN de su plataforma, la guarda en la caché
//! y devuelve la ruta del archivo; la interfaz la dibuja desde disco, sin hacer red.

use crate::chat_content::emote_image_url;
use std::{error::Error, fmt, future::Future, path::PathBuf, pin::Pin};
use syon_domain::Platform;

/// Tamaño máximo de una imagen de emote, en bytes. Un emote pesa decenas de kilobytes; lo que pase de esto no se guarda.
pub const MAX_IMAGE_BYTES: usize = 2 * 1024 * 1024;

/// Emote cuya imagen se pide. Solo se construye con un identificador válido y la dirección sale del CDN fijo de su
/// plataforma, así que ni el puerto ni sus adaptadores reciben nunca una dirección escrita por un espectador.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EmoteImage {
    platform: Platform,
    id: String,
    url: String,
}

impl EmoteImage {
    /// El emote `id` de `platform`; `None` si el identificador no sirve para armar la dirección de su imagen.
    #[must_use]
    pub fn new(platform: Platform, id: &str) -> Option<Self> {
        let url = emote_image_url(platform, id)?;
        Some(Self {
            platform,
            id: id.to_owned(),
            url,
        })
    }

    /// Plataforma del emote.
    #[must_use]
    pub fn platform(&self) -> Platform {
        self.platform
    }

    /// Identificador del emote en su plataforma: letras, cifras, guion y guion bajo, hasta 64 caracteres.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Dirección de la imagen en el CDN de la plataforma.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }
}

/// Por qué no se pudo obtener la imagen de un emote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageError {
    /// No hubo respuesta: sin red, plazo agotado o conexión rechazada.
    Unreachable(String),
    /// El CDN contestó con un estado que no es de éxito.
    Rejected(u16),
    /// La imagen pesa más de [`MAX_IMAGE_BYTES`].
    TooLarge,
    /// Lo recibido no es una imagen que la interfaz sepa dibujar.
    NotAnImage,
    /// No se pudo guardar en la caché.
    Storage(String),
}

impl fmt::Display for ImageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreachable(reason) => write!(f, "no se pudo descargar la imagen: {reason}"),
            Self::Rejected(status) => write!(f, "el servidor de imágenes contestó {status}"),
            Self::TooLarge => write!(f, "la imagen es demasiado grande"),
            Self::NotAnImage => write!(f, "lo recibido no es una imagen válida"),
            Self::Storage(reason) => write!(f, "no se pudo guardar la imagen: {reason}"),
        }
    }
}

impl Error for ImageError {}

/// Futuro de [`ImageStore::fetch`]: la ruta del archivo de la imagen.
pub type ImageFuture<'a> = Pin<Box<dyn Future<Output = Result<PathBuf, ImageError>> + Send + 'a>>;

/// Obtiene la imagen de un emote como archivo local.
pub trait ImageStore: Send + Sync {
    /// Ruta del archivo con la imagen de `emote`. Si ya está en la caché la devuelve sin pedir nada; si no, la descarga
    /// y la guarda antes. No reintenta: eso es política de quien llama.
    fn fetch<'a>(&'a self, emote: &'a EmoteImage) -> ImageFuture<'a>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_emote_valido_trae_la_direccion_de_su_cdn() {
        let twitch = EmoteImage::new(Platform::Twitch, "25").expect("id válido");
        assert_eq!(twitch.platform(), Platform::Twitch);
        assert_eq!(twitch.id(), "25");
        assert_eq!(
            twitch.url(),
            "https://static-cdn.jtvnw.net/emoticons/v2/25/default/dark/2.0"
        );
        let kick = EmoteImage::new(Platform::Kick, "37226").expect("id válido");
        assert_eq!(kick.url(), "https://files.kick.com/emotes/37226/fullsize");
    }

    #[test]
    fn un_identificador_raro_no_construye_el_emote() {
        for id in ["", "..", "a/b", "a b", "a?x=1", "ñ"] {
            assert_eq!(EmoteImage::new(Platform::Twitch, id), None, "{id:?}");
        }
    }

    #[test]
    fn el_mismo_emote_es_la_misma_clave() {
        let a = EmoteImage::new(Platform::Twitch, "25").expect("id válido");
        let b = EmoteImage::new(Platform::Twitch, "25").expect("id válido");
        let otra_plataforma = EmoteImage::new(Platform::Kick, "25").expect("id válido");
        assert_eq!(a, b);
        assert_ne!(a, otra_plataforma);
    }

    #[test]
    fn los_errores_se_explican_en_espanol() {
        assert_eq!(
            ImageError::Rejected(404).to_string(),
            "el servidor de imágenes contestó 404"
        );
        assert_eq!(
            ImageError::TooLarge.to_string(),
            "la imagen es demasiado grande"
        );
    }
}
