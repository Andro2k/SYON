//! Adaptador de GIPHY: busca un GIF y lo guarda en `<caché>/gifs`. La clave viaja en la dirección de la
//! búsqueda, así que ningún error reproduce el texto de `reqwest`.

use crate::{
    CONNECT_TIMEOUT, REQUEST_TIMEOUT, USER_AGENT,
    sniff::extension,
    store::{describe, download_bytes},
};
use reqwest::{Client, Error as ReqwestError, redirect::Policy};
use serde_json::Value;
use std::{
    fmt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
use syon_app::{GifError, GifFuture, GifRating, GifSearch, ImageError, giphy_link_id};
use tokio::fs;

const SEARCH_URL: &str = "https://api.giphy.com/v1/gifs/search";
const GIF_URL: &str = "https://api.giphy.com/v1/gifs";
/// Versiones de un GIF, de la preferida a la más ligera.
const RENDITIONS: [&str; 3] = [
    "fixed_height",
    "fixed_height_downsampled",
    "fixed_height_small",
];

/// Implementa [`GifSearch`] contra la API de GIPHY.
pub struct HttpGifSearch {
    client: Client,
    folder: PathBuf,
    api_key: String,
    rating: GifRating,
    temp_counter: AtomicU64,
}

impl fmt::Debug for HttpGifSearch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpGifSearch")
            .field("folder", &self.folder)
            .field("rating", &self.rating)
            .finish_non_exhaustive()
    }
}

impl HttpGifSearch {
    /// Buscador que guarda bajo `cache_dir/gifs`.
    pub fn new(cache_dir: &Path, api_key: String, rating: GifRating) -> Result<Self, ReqwestError> {
        let client = Client::builder()
            .redirect(Policy::none())
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .user_agent(USER_AGENT)
            .build()?;
        Ok(Self {
            client,
            folder: cache_dir.join("gifs"),
            api_key,
            rating,
            temp_counter: AtomicU64::new(0),
        })
    }

    async fn get_json(&self, url: &str, params: &[(&str, &str)]) -> Result<Value, GifError> {
        let unreachable = |error: ReqwestError| GifError::Unreachable(describe(&error).to_owned());
        let response = self
            .client
            .get(url)
            .query(&[("api_key", self.api_key.as_str())])
            .query(params)
            .send()
            .await
            .map_err(unreachable)?;
        let status = response.status();
        if !status.is_success() {
            return Err(GifError::Rejected(status.as_u16()));
        }
        let body = response.bytes().await.map_err(unreachable)?;
        serde_json::from_slice(&body).map_err(|_| GifError::Unusable)
    }

    /// El primer resultado de buscar `query`.
    async fn search(&self, query: &str) -> Result<Value, GifError> {
        let params = [
            ("q", query),
            ("limit", "1"),
            ("rating", self.rating.as_str()),
        ];
        let answer = self.get_json(SEARCH_URL, &params).await?;
        answer["data"].get(0).cloned().ok_or(GifError::NoResults)
    }

    /// El GIF de un enlace. Pedir por identificador no filtra, así que la clasificación se comprueba aquí.
    async fn by_id(&self, id: &str) -> Result<Value, GifError> {
        let mut answer = self.get_json(&format!("{GIF_URL}/{id}"), &[]).await?;
        let item = answer["data"].take();
        if item["id"].as_str().is_none() {
            return Err(GifError::NoResults);
        }
        if !within_rating(self.rating, item["rating"].as_str()) {
            return Err(GifError::NotAllowed);
        }
        Ok(item)
    }

    async fn load(&self, query: &str) -> Result<PathBuf, GifError> {
        let first = match giphy_link_id(query) {
            Some(id) => self.by_id(id).await?,
            None => self.search(query).await?,
        };
        let id = first["id"]
            .as_str()
            .filter(|id| is_safe_id(id))
            .ok_or(GifError::Unusable)?;
        let target = self.folder.join(format!("{id}.gif"));
        if fs::try_exists(&target).await.unwrap_or(false) {
            return Ok(target);
        }
        for rendition in RENDITIONS {
            let Some(url) = first["images"][rendition]["url"]
                .as_str()
                .filter(|url| is_giphy_media_url(url))
            else {
                continue;
            };
            match download_bytes(&self.client, url).await {
                Ok(bytes) if extension(&bytes) == Some("gif") => {
                    return self.store(&target, &bytes).await;
                }
                Ok(_) | Err(ImageError::TooLarge) => {}
                Err(ImageError::Rejected(status)) => return Err(GifError::Rejected(status)),
                Err(error) => return Err(GifError::Unreachable(error.to_string())),
            }
        }
        Err(GifError::Unusable)
    }

    /// Escribe en un temporal y renombra, para no dejar archivos a medias.
    async fn store(&self, target: &Path, bytes: &[u8]) -> Result<PathBuf, GifError> {
        let storage = |error: std::io::Error| GifError::Storage(error.kind().to_string());
        fs::create_dir_all(&self.folder).await.map_err(storage)?;
        let number = self.temp_counter.fetch_add(1, Ordering::Relaxed);
        let temp = self.folder.join(format!("{number}.part"));
        fs::write(&temp, bytes).await.map_err(storage)?;
        if let Err(error) = fs::rename(&temp, target).await {
            let _ = fs::remove_file(&temp).await;
            if !fs::try_exists(target).await.unwrap_or(false) {
                return Err(storage(error));
            }
        }
        Ok(target.to_path_buf())
    }
}

impl GifSearch for HttpGifSearch {
    fn fetch<'a>(&'a self, query: &'a str) -> GifFuture<'a> {
        Box::pin(self.load(query))
    }
}

/// Si la clasificación que declara GIPHY cabe en la permitida; sin clasificación no se admite.
fn within_rating(allowed: GifRating, rating: Option<&str>) -> bool {
    match rating {
        Some("y" | "g") => true,
        Some("pg") => allowed != GifRating::G,
        Some("pg-13") => allowed == GifRating::Pg13,
        _ => false,
    }
}

/// El identificador nombra un archivo: solo letras, cifras, guion y guion bajo.
fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Solo se descarga de los servidores de medios de GIPHY, aunque la respuesta diga otra cosa.
fn is_giphy_media_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    (host == "i.giphy.com" || (host.starts_with("media") && host.ends_with(".giphy.com")))
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_acepta_los_servidores_de_medios_de_giphy() {
        assert!(is_giphy_media_url(
            "https://media2.giphy.com/media/a/200.gif"
        ));
        assert!(!is_giphy_media_url("http://media.giphy.com/a.gif"));
        assert!(!is_giphy_media_url(
            "https://media.giphy.com.evil.test/a.gif"
        ));
        assert!(!is_giphy_media_url("https://media@evil.test/.giphy.com"));
    }

    #[test]
    fn un_enlace_no_salta_la_clasificacion() {
        assert!(within_rating(GifRating::G, Some("g")));
        assert!(!within_rating(GifRating::G, Some("pg")));
        assert!(!within_rating(GifRating::Pg13, Some("r")));
        assert!(!within_rating(GifRating::Pg13, None));
    }

    #[test]
    fn un_identificador_no_puede_salir_de_la_carpeta() {
        assert!(is_safe_id("3o7TKsQ8gqVrxBq"));
        assert!(!is_safe_id("../secreto"));
    }
}
