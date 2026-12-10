//! Puerto que descarga la imagen de un avatar desde la dirección que dio la plataforma
//! ([ADR-0043](../../../docs/adr/0043-avatares-de-usuarios-en-sqlite.md)).

use crate::AvatarFormat;
use std::{error::Error, fmt, future::Future, pin::Pin};
use syon_domain::Platform;

/// Una imagen descargada: sus bytes tal como llegaron y el formato que tienen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchedAvatar {
    /// Formato reconocido por los primeros bytes, no por lo que diga el servidor.
    pub format: AvatarFormat,
    /// Los bytes de la imagen.
    pub bytes: Vec<u8>,
}

/// Motivo por el que no se pudo bajar un avatar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AvatarFetchError {
    /// La dirección no es `https` ni de un servidor de imágenes de la plataforma.
    Untrusted,
    /// El servidor respondió con un código que no es de éxito.
    Rejected(u16),
    /// No se pudo conectar o se cortó la descarga. Sin la dirección.
    Unreachable(String),
    /// La imagen pasa del tamaño máximo.
    TooLarge,
    /// Lo recibido no es un PNG, JPEG, WebP ni GIF.
    NotAnImage,
}

impl fmt::Display for AvatarFetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Untrusted => f.write_str("la dirección del avatar no es de confianza"),
            Self::Rejected(status) => write!(f, "el servidor de imágenes respondió {status}"),
            Self::Unreachable(detail) => write!(f, "no se pudo bajar el avatar: {detail}"),
            Self::TooLarge => f.write_str("el avatar es demasiado grande"),
            Self::NotAnImage => f.write_str("lo que llegó como avatar no es una imagen"),
        }
    }
}

impl Error for AvatarFetchError {}

/// Futuro en caja que devuelve [`AvatarFetcher::fetch`] para que el trait sea un objeto.
pub type AvatarFetchFuture<'a> =
    Pin<Box<dyn Future<Output = Result<FetchedAvatar, AvatarFetchError>> + Send + 'a>>;

/// Puerto de descarga de avatares.
pub trait AvatarFetcher: Send + Sync {
    /// Baja la imagen de `url`, que debe pasar [`is_trusted_avatar_url`](crate::is_trusted_avatar_url) para `platform`.
    /// No sigue redirecciones y no acepta más de [`MAX_AVATAR_BYTES`](crate::MAX_AVATAR_BYTES).
    fn fetch<'a>(&'a self, platform: Platform, url: &'a str) -> AvatarFetchFuture<'a>;
}
