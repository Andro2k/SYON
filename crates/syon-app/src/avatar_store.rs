//! Puerto del almacén de avatares de los usuarios del chat ([ADR-0043](../../../docs/adr/0043-avatares-de-usuarios-en-sqlite.md)).
//! Guarda la imagen tal como la sirve la plataforma, con su formato y la fecha de descarga, y borra lo que lleva mucho
//! sin renovarse. La política de plazos es pura y vive aquí; el adaptador solo guarda y lee.

use std::{error::Error, fmt};
use syon_domain::{Platform, Timestamp};

/// Tamaño máximo de un avatar, en bytes. Uno de 64 a 70 px pesa pocos kilobytes; lo que pase de esto no se guarda.
pub const MAX_AVATAR_BYTES: usize = 1024 * 1024;

/// Longitud máxima de un identificador de usuario.
const MAX_USER_ID_LEN: usize = 64;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// Desde cuándo un avatar se considera viejo y conviene volver a pedirlo: 7 días.
pub const AVATAR_REFRESH_AFTER_MS: i64 = 7 * DAY_MS;

/// Desde cuándo un avatar se borra del almacén: 30 días sin renovarse.
pub const AVATAR_KEEP_FOR_MS: i64 = 30 * DAY_MS;

/// Usuario de una plataforma al que pertenece un avatar. Solo se construye con un identificador válido.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AvatarKey {
    platform: Platform,
    user_id: String,
}

impl AvatarKey {
    /// El usuario `user_id` de `platform`; `None` si el identificador está vacío, pasa de 64 caracteres o lleva algo que
    /// no sea letra, cifra, guion o guion bajo.
    #[must_use]
    pub fn new(platform: Platform, user_id: &str) -> Option<Self> {
        let valid = !user_id.is_empty()
            && user_id.len() <= MAX_USER_ID_LEN
            && user_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        valid.then(|| Self {
            platform,
            user_id: user_id.to_owned(),
        })
    }

    /// Plataforma del usuario.
    #[must_use]
    pub fn platform(&self) -> Platform {
        self.platform
    }

    /// Identificador del usuario en su plataforma.
    #[must_use]
    pub fn user_id(&self) -> &str {
        &self.user_id
    }
}

/// Formato de la imagen de un avatar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvatarFormat {
    /// PNG.
    Png,
    /// JPEG.
    Jpeg,
    /// WebP.
    Webp,
    /// GIF.
    Gif,
}

impl AvatarFormat {
    /// Nombre con el que se guarda: `png`, `jpeg`, `webp` o `gif`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpeg",
            Self::Webp => "webp",
            Self::Gif => "gif",
        }
    }

    /// El formato con ese nombre; `None` si no es uno de los cuatro.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        [Self::Png, Self::Jpeg, Self::Webp, Self::Gif]
            .into_iter()
            .find(|format| format.as_str() == name)
    }
}

/// Un avatar guardado: la imagen y de dónde y cuándo se bajó.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredAvatar {
    source_url: String,
    format: AvatarFormat,
    bytes: Vec<u8>,
    fetched_at: Timestamp,
}

impl StoredAvatar {
    /// Avatar bajado de `source_url` en `fetched_at`. Falla si la imagen está vacía o pasa de [`MAX_AVATAR_BYTES`].
    pub fn new(
        source_url: &str,
        format: AvatarFormat,
        bytes: Vec<u8>,
        fetched_at: Timestamp,
    ) -> Result<Self, AvatarStoreError> {
        if bytes.is_empty() {
            return Err(AvatarStoreError::Empty);
        }
        if bytes.len() > MAX_AVATAR_BYTES {
            return Err(AvatarStoreError::TooLarge);
        }
        Ok(Self {
            source_url: source_url.to_owned(),
            format,
            bytes,
            fetched_at,
        })
    }

    /// Dirección de la que se bajó la imagen.
    #[must_use]
    pub fn source_url(&self) -> &str {
        &self.source_url
    }

    /// Formato de la imagen.
    #[must_use]
    pub fn format(&self) -> AvatarFormat {
        self.format
    }

    /// Bytes de la imagen, tal como los sirvió la plataforma.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Cuándo se bajó.
    #[must_use]
    pub fn fetched_at(&self) -> Timestamp {
        self.fetched_at
    }

    /// `true` si lleva [`AVATAR_REFRESH_AFTER_MS`] o más desde que se bajó y conviene renovarlo. Un avatar «del
    /// futuro» (el reloj retrocedió) no está viejo.
    #[must_use]
    pub fn is_stale(&self, now: Timestamp) -> bool {
        now.as_unix_ms()
            .saturating_sub(self.fetched_at.as_unix_ms())
            >= AVATAR_REFRESH_AFTER_MS
    }
}

/// Instante anterior al cual un avatar se borra: lo descargado antes de este corte lleva [`AVATAR_KEEP_FOR_MS`] o más.
#[must_use]
pub fn prune_cutoff(now: Timestamp) -> Timestamp {
    Timestamp::from_unix_ms(now.as_unix_ms().saturating_sub(AVATAR_KEEP_FOR_MS))
}

/// Por qué no se pudo guardar o leer un avatar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AvatarStoreError {
    /// La imagen no trae bytes.
    Empty,
    /// La imagen pesa más de [`MAX_AVATAR_BYTES`].
    TooLarge,
    /// Fallo del almacén, sin rutas ni datos privados.
    Store(String),
}

impl fmt::Display for AvatarStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("el avatar no trae imagen"),
            Self::TooLarge => f.write_str("el avatar es demasiado grande"),
            Self::Store(detail) => write!(f, "no se pudo acceder a los avatares: {detail}"),
        }
    }
}

impl Error for AvatarStoreError {}

/// Puerto de almacenamiento de los avatares. Un fallo se devuelve siempre.
pub trait AvatarStore: Send + Sync {
    /// El avatar guardado de `key`, aunque ya esté viejo (decide quien llama si lo renueva); `None` si no hay.
    fn load(&self, key: &AvatarKey) -> Result<Option<StoredAvatar>, AvatarStoreError>;

    /// Guarda el avatar de `key` y sustituye el que hubiera.
    fn save(&self, key: &AvatarKey, avatar: &StoredAvatar) -> Result<(), AvatarStoreError>;

    /// Borra los avatares descargados antes de `cutoff` y devuelve cuántos eran. Pásale [`prune_cutoff`].
    fn prune(&self, cutoff: Timestamp) -> Result<usize, AvatarStoreError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: i64) -> Timestamp {
        Timestamp::from_unix_ms(ms)
    }

    fn avatar(fetched_at: Timestamp) -> StoredAvatar {
        StoredAvatar::new(
            "https://files.kick.com/a.png",
            AvatarFormat::Png,
            vec![1, 2, 3],
            fetched_at,
        )
        .expect("avatar válido")
    }

    #[test]
    fn la_clave_acepta_ids_normales_y_rechaza_los_raros() {
        let key = AvatarKey::new(Platform::Twitch, "12826_ab-C").expect("id válido");
        assert_eq!(key.platform(), Platform::Twitch);
        assert_eq!(key.user_id(), "12826_ab-C");
        for id in ["", "..", "a/b", "a b", "a?x=1", "ñ", &"x".repeat(65)] {
            assert_eq!(AvatarKey::new(Platform::Kick, id), None, "{id:?}");
        }
    }

    #[test]
    fn el_mismo_usuario_de_otra_plataforma_es_otra_clave() {
        let kick = AvatarKey::new(Platform::Kick, "1").unwrap();
        let twitch = AvatarKey::new(Platform::Twitch, "1").unwrap();
        assert_ne!(kick, twitch);
    }

    #[test]
    fn los_formatos_se_nombran_y_se_leen_de_ida_y_vuelta() {
        for format in [
            AvatarFormat::Png,
            AvatarFormat::Jpeg,
            AvatarFormat::Webp,
            AvatarFormat::Gif,
        ] {
            assert_eq!(AvatarFormat::parse(format.as_str()), Some(format));
        }
        assert_eq!(AvatarFormat::parse("bmp"), None);
    }

    #[test]
    fn una_imagen_vacia_o_enorme_no_se_acepta() {
        let empty = StoredAvatar::new("u", AvatarFormat::Png, Vec::new(), at(0));
        assert_eq!(empty, Err(AvatarStoreError::Empty));
        let big = StoredAvatar::new("u", AvatarFormat::Png, vec![0; MAX_AVATAR_BYTES + 1], at(0));
        assert_eq!(big, Err(AvatarStoreError::TooLarge));
        let limit = StoredAvatar::new("u", AvatarFormat::Png, vec![0; MAX_AVATAR_BYTES], at(0));
        assert!(limit.is_ok());
    }

    #[test]
    fn un_avatar_envejece_a_los_siete_dias_justos() {
        let stored = avatar(at(1_000));
        assert!(!stored.is_stale(at(1_000)));
        assert!(!stored.is_stale(at(1_000 + AVATAR_REFRESH_AFTER_MS - 1)));
        assert!(stored.is_stale(at(1_000 + AVATAR_REFRESH_AFTER_MS)));
        // Si el reloj retrocede, no se pide de nuevo sin parar.
        assert!(!stored.is_stale(at(0)));
    }

    #[test]
    fn el_corte_de_limpieza_queda_treinta_dias_atras() {
        let now = at(100 * DAY_MS);
        assert_eq!(prune_cutoff(now), at(70 * DAY_MS));
        assert_eq!(
            prune_cutoff(at(i64::MIN)),
            at(i64::MIN),
            "no desborda con una hora absurda"
        );
    }
}
