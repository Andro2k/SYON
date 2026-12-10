//! Descargador de avatares ([ADR-0043](../../../docs/adr/0043-avatares-de-usuarios-en-sqlite.md)): implementa el puerto
//! `AvatarFetcher` con `reqwest`. Solo pide direcciones que pasan `is_trusted_avatar_url`, no sigue redirecciones,
//! corta lo que pase del tamaño máximo y reconoce el formato por los primeros bytes, no por lo que diga el servidor.

use crate::{
    sniff::extension,
    store::{CONNECT_TIMEOUT, REQUEST_TIMEOUT, USER_AGENT, describe},
};
use reqwest::{Client, Error as ReqwestError, redirect::Policy};
use syon_app::{
    AvatarFetchError, AvatarFetchFuture, AvatarFetcher, AvatarFormat, FetchedAvatar,
    MAX_AVATAR_BYTES, is_trusted_avatar_url,
};
use syon_domain::Platform;

/// Baja avatares de los servidores de imágenes de Kick y Twitch. Implementa [`AvatarFetcher`].
#[derive(Debug)]
pub struct HttpAvatarFetcher {
    client: Client,
}

impl HttpAvatarFetcher {
    /// Descargador con los mismos plazos que el de emotes ([`CONNECT_TIMEOUT`] y [`REQUEST_TIMEOUT`]).
    pub fn new() -> Result<Self, ReqwestError> {
        let client = Client::builder()
            .redirect(Policy::none())
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .user_agent(USER_AGENT)
            .build()?;
        Ok(Self { client })
    }

    async fn fetch_trusted(
        &self,
        platform: Platform,
        url: &str,
    ) -> Result<FetchedAvatar, AvatarFetchError> {
        if !is_trusted_avatar_url(platform, url) {
            return Err(AvatarFetchError::Untrusted);
        }
        self.download(url).await
    }

    /// Descarga sin mirar de quién es la dirección: solo la llaman `fetch_trusted` y las pruebas, que usan un servidor
    /// local sin `https`.
    async fn download(&self, url: &str) -> Result<FetchedAvatar, AvatarFetchError> {
        let mut response = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|error| AvatarFetchError::Unreachable(describe(&error).to_owned()))?;
        let status = response.status();
        if !status.is_success() {
            return Err(AvatarFetchError::Rejected(status.as_u16()));
        }
        if response
            .content_length()
            .is_some_and(|length| length > MAX_AVATAR_BYTES as u64)
        {
            return Err(AvatarFetchError::TooLarge);
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| AvatarFetchError::Unreachable(describe(&error).to_owned()))?
        {
            if bytes.len() + chunk.len() > MAX_AVATAR_BYTES {
                return Err(AvatarFetchError::TooLarge);
            }
            bytes.extend_from_slice(&chunk);
        }
        let format = match extension(&bytes) {
            Some("png") => AvatarFormat::Png,
            Some("gif") => AvatarFormat::Gif,
            Some("webp") => AvatarFormat::Webp,
            Some("jpg") => AvatarFormat::Jpeg,
            _ => return Err(AvatarFetchError::NotAnImage),
        };
        Ok(FetchedAvatar { format, bytes })
    }
}

impl AvatarFetcher for HttpAvatarFetcher {
    fn fetch<'a>(&'a self, platform: Platform, url: &'a str) -> AvatarFetchFuture<'a> {
        Box::pin(self.fetch_trusted(platform, url))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{FakeServer, Reply};

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n-resto-de-la-imagen-";
    const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3];

    fn fetcher() -> HttpAvatarFetcher {
        HttpAvatarFetcher::new().expect("el cliente se construye")
    }

    fn big() -> Vec<u8> {
        let mut bytes = PNG.to_vec();
        bytes.resize(MAX_AVATAR_BYTES + 1, 0);
        bytes
    }

    #[tokio::test]
    async fn baja_una_imagen_y_reconoce_su_formato_por_los_bytes() {
        let server = FakeServer::start(vec![Reply::ok(PNG), Reply::ok(JPEG)]).await;
        let url = format!("{}/a", server.url());

        let png = fetcher().download(&url).await.unwrap();
        assert_eq!(png.format, AvatarFormat::Png);
        assert_eq!(png.bytes, PNG);
        let jpeg = fetcher().download(&url).await.unwrap();
        assert_eq!(jpeg.format, AvatarFormat::Jpeg);
    }

    #[tokio::test]
    async fn un_codigo_de_error_o_una_redireccion_es_un_rechazo() {
        let server = FakeServer::start(vec![Reply::status(404), Reply::status(302)]).await;
        let url = format!("{}/a", server.url());
        assert_eq!(
            fetcher().download(&url).await,
            Err(AvatarFetchError::Rejected(404))
        );
        assert_eq!(
            fetcher().download(&url).await,
            Err(AvatarFetchError::Rejected(302))
        );
    }

    #[tokio::test]
    async fn lo_que_no_es_una_imagen_no_se_acepta() {
        let server = FakeServer::start(vec![Reply::ok(b"<html>no soy una imagen</html>")]).await;
        let url = format!("{}/a", server.url());
        assert_eq!(
            fetcher().download(&url).await,
            Err(AvatarFetchError::NotAnImage)
        );
    }

    #[tokio::test]
    async fn una_imagen_enorme_se_corta_con_o_sin_content_length() {
        let server =
            FakeServer::start(vec![Reply::ok(&big()), Reply::ok(&big()).without_length()]).await;
        let url = format!("{}/a", server.url());
        assert_eq!(
            fetcher().download(&url).await,
            Err(AvatarFetchError::TooLarge)
        );
        assert_eq!(
            fetcher().download(&url).await,
            Err(AvatarFetchError::TooLarge)
        );
    }

    #[tokio::test]
    async fn una_direccion_que_no_es_de_confianza_ni_se_pide() {
        let server = FakeServer::start(vec![Reply::ok(PNG)]).await;
        let url = format!("{}/a.png", server.url());
        assert_eq!(
            fetcher().fetch(Platform::Kick, &url).await,
            Err(AvatarFetchError::Untrusted)
        );
        assert!(server.paths().is_empty());
    }
}
