//! Pregunta a GitHub Releases por la última versión publicada de SYON.

mod download;

pub use download::GithubInstaller;

use reqwest::{Client, StatusCode, redirect::Policy};
use std::time::Duration;
use syon_app::{Release, UpdateError, UpdateFuture, UpdateSource, Version};

/// `latest` ya excluye borradores y versiones preliminares.
const LATEST_URL: &str = "https://api.github.com/repos/Andro2k/syon/releases/latest";
/// Solo se ofrece abrir páginas de este repositorio, aunque la respuesta diga otra cosa.
const RELEASES_PREFIX: &str = "https://github.com/andro2k/syon/releases/";
const USER_AGENT: &str = concat!("syon/", env!("CARGO_PKG_VERSION"));
const TIMEOUT: Duration = Duration::from_secs(10);

/// Implementa [`UpdateSource`] contra GitHub.
pub struct GithubReleases {
    client: Client,
}

impl GithubReleases {
    /// Crea el cliente HTTP.
    ///
    /// # Errors
    ///
    /// Si no se puede preparar TLS.
    pub fn new() -> Result<Self, UpdateError> {
        let client = Client::builder()
            .redirect(Policy::none())
            .timeout(TIMEOUT)
            .user_agent(USER_AGENT)
            .build()
            .map_err(|error| UpdateError::Unreachable(error.to_string()))?;
        Ok(Self { client })
    }

    async fn fetch(&self) -> Result<Option<Release>, UpdateError> {
        let unreachable = |error: reqwest::Error| UpdateError::Unreachable(error.to_string());
        let response = self
            .client
            .get(LATEST_URL)
            .send()
            .await
            .map_err(unreachable)?;
        match response.status() {
            StatusCode::NOT_FOUND => Ok(None),
            status if !status.is_success() => Err(UpdateError::Rejected(status.as_u16())),
            _ => parse(&response.bytes().await.map_err(unreachable)?).map(Some),
        }
    }
}

impl UpdateSource for GithubReleases {
    fn latest(&self) -> UpdateFuture<'_> {
        Box::pin(self.fetch())
    }
}

fn parse(body: &[u8]) -> Result<Release, UpdateError> {
    let json: serde_json::Value =
        serde_json::from_slice(body).map_err(|_| UpdateError::Unusable)?;
    let version = json["tag_name"].as_str().and_then(Version::parse);
    let page = json["html_url"]
        .as_str()
        .filter(|url| url.to_ascii_lowercase().starts_with(RELEASES_PREFIX));
    match (version, page) {
        (Some(version), Some(page)) => Ok(Release {
            version,
            page: page.to_owned(),
        }),
        _ => Err(UpdateError::Unusable),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lee_la_etiqueta_y_la_pagina() {
        let release = parse(
            br#"{"tag_name":"v0.10.0","html_url":"https://github.com/Andro2k/SYON/releases/tag/v0.10.0"}"#,
        )
        .unwrap();
        assert_eq!(release.version.to_string(), "0.10.0");
    }

    #[test]
    fn rechaza_una_pagina_ajena_y_una_respuesta_rota() {
        for body in [
            &br#"{"tag_name":"v1.0.0","html_url":"https://example.com/x"}"#[..],
            br#"{"tag_name":"nightly","html_url":"https://github.com/Andro2k/syon/releases/tag/nightly"}"#,
            b"no es json",
        ] {
            assert_eq!(parse(body), Err(UpdateError::Unusable));
        }
    }
}
