//! El almacén: caché en disco y descarga con `reqwest`.

use crate::sniff::{EXTENSIONS, extension};
use reqwest::{Client, Error as ReqwestError, redirect::Policy};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};
use syon_app::{EmoteImage, ImageError, ImageFuture, ImageStore, MAX_IMAGE_BYTES};
use syon_domain::Platform;
use tokio::fs;

/// Plazo para abrir la conexión.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
/// Plazo total de una descarga.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// Valor de la cabecera `User-Agent`.
pub const USER_AGENT: &str = "SYON-Assets/1";

/// Carpeta de las imágenes dentro de la caché.
const IMAGES_DIR: &str = "emotes";

/// Guarda las imágenes de emotes en `<caché>/emotes/<plataforma>/` y las baja de su CDN cuando faltan. Implementa
/// [`ImageStore`].
#[derive(Debug)]
pub struct HttpImageStore {
    client: Client,
    root: PathBuf,
    /// Cambia el origen de las descargas; solo lo usan las pruebas, que no salen a internet.
    #[cfg(test)]
    origin: Option<String>,
    /// Numera los archivos temporales para que dos descargas del mismo emote no se pisen.
    temp_counter: AtomicU64,
}

impl HttpImageStore {
    /// Almacén que guarda bajo `cache_dir/emotes`, con [`CONNECT_TIMEOUT`] y [`REQUEST_TIMEOUT`]. No crea carpetas hasta
    /// que guarda la primera imagen.
    pub fn new(cache_dir: &Path) -> Result<Self, ReqwestError> {
        Self::with_timeouts(cache_dir, CONNECT_TIMEOUT, REQUEST_TIMEOUT)
    }

    /// Como [`HttpImageStore::new`] con plazos propios.
    pub fn with_timeouts(
        cache_dir: &Path,
        connect: Duration,
        total: Duration,
    ) -> Result<Self, ReqwestError> {
        let client = Client::builder()
            .redirect(Policy::none())
            .connect_timeout(connect)
            .timeout(total)
            .user_agent(USER_AGENT)
            .build()?;
        Ok(Self {
            client,
            root: cache_dir.join(IMAGES_DIR),
            #[cfg(test)]
            origin: None,
            temp_counter: AtomicU64::new(0),
        })
    }

    /// Archivo ya guardado de `emote`, si lo hay.
    async fn cached(&self, emote: &EmoteImage) -> Option<PathBuf> {
        let folder = self.folder(emote);
        for ext in EXTENSIONS {
            let path = folder.join(format!("{}.{ext}", emote.id()));
            if fs::try_exists(&path).await.unwrap_or(false) {
                return Some(path);
            }
        }
        None
    }

    fn folder(&self, emote: &EmoteImage) -> PathBuf {
        self.root.join(platform_folder(emote.platform()))
    }

    fn url_for(&self, emote: &EmoteImage) -> String {
        #[cfg(test)]
        if let Some(origin) = &self.origin {
            return format!(
                "{origin}/{}/{}",
                platform_folder(emote.platform()),
                emote.id()
            );
        }
        emote.url().to_owned()
    }

    async fn download(&self, emote: &EmoteImage) -> Result<Vec<u8>, ImageError> {
        download_bytes(&self.client, &self.url_for(emote)).await
    }

    /// Guarda `bytes` en un archivo temporal y lo renombra: la caché no tiene archivos a medias.
    async fn store(
        &self,
        emote: &EmoteImage,
        extension: &str,
        bytes: &[u8],
    ) -> Result<PathBuf, ImageError> {
        let folder = self.folder(emote);
        fs::create_dir_all(&folder).await.map_err(storage)?;
        let target = folder.join(format!("{}.{extension}", emote.id()));
        let number = self.temp_counter.fetch_add(1, Ordering::Relaxed);
        let temp = folder.join(format!("{}.{number}.part", emote.id()));
        if let Err(error) = fs::write(&temp, bytes).await {
            let _ = fs::remove_file(&temp).await;
            return Err(storage(error));
        }
        if let Err(error) = fs::rename(&temp, &target).await {
            let _ = fs::remove_file(&temp).await;
            // En Windows el renombrado falla si otra descarga del mismo emote ya dejó el archivo: sirve ese.
            if fs::try_exists(&target).await.unwrap_or(false) {
                return Ok(target);
            }
            return Err(storage(error));
        }
        Ok(target)
    }

    async fn load(&self, emote: &EmoteImage) -> Result<PathBuf, ImageError> {
        if let Some(path) = self.cached(emote).await {
            return Ok(path);
        }
        let bytes = self.download(emote).await?;
        let extension = extension(&bytes).ok_or(ImageError::NotAnImage)?;
        self.store(emote, extension, &bytes).await
    }
}

impl ImageStore for HttpImageStore {
    fn fetch<'a>(&'a self, emote: &'a EmoteImage) -> ImageFuture<'a> {
        Box::pin(self.load(emote))
    }
}

/// Baja `url` con `client` y devuelve sus bytes, con las mismas reglas para todo lo que se guarda en la caché: sin seguir
/// redirecciones, solo con respuesta 2xx y sin pasar de [`MAX_IMAGE_BYTES`], lo diga o no la cabecera de longitud.
pub(crate) async fn download_bytes(client: &Client, url: &str) -> Result<Vec<u8>, ImageError> {
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|error| ImageError::Unreachable(describe(&error).to_owned()))?;
    let status = response.status();
    if !status.is_success() {
        return Err(ImageError::Rejected(status.as_u16()));
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_IMAGE_BYTES as u64)
    {
        return Err(ImageError::TooLarge);
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| ImageError::Unreachable(describe(&error).to_owned()))?
    {
        if bytes.len() + chunk.len() > MAX_IMAGE_BYTES {
            return Err(ImageError::TooLarge);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

/// Carpeta de cada plataforma dentro de `images`.
fn platform_folder(platform: Platform) -> &'static str {
    match platform {
        Platform::Kick => "kick",
        Platform::Twitch => "twitch",
        Platform::YouTube => "youtube",
    }
}

pub(crate) fn storage(error: std::io::Error) -> ImageError {
    ImageError::Storage(error.kind().to_string())
}

/// Descripción corta de un fallo de red. El texto de `reqwest` incluye la dirección, así que nunca se reproduce.
pub(crate) fn describe(error: &ReqwestError) -> &'static str {
    if error.is_timeout() {
        "plazo agotado"
    } else if error.is_connect() {
        "no se pudo conectar"
    } else if error.is_request() {
        "error al enviar la petición"
    } else {
        "error de red"
    }
}

#[cfg(test)]
mod tests;
