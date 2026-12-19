//! Quién contribuye al repositorio, con su imagen de perfil, para «Acerca de».

use reqwest::{Client, StatusCode, redirect::Policy};
use std::{sync::Arc, time::Duration};
use syon_app::{
    AvatarFormat, Contributor, ContributorAvatar, ContributorSource, ContributorsFuture,
    UpdateError,
};

const CONTRIBUTORS_URL: &str = "https://api.github.com/repos/Andro2k/syon/contributors?per_page=12";
const PROFILE_PREFIX: &str = "https://github.com/";
/// Las imágenes de perfil solo se bajan de aquí, aunque la respuesta diga otra cosa.
const AVATAR_PREFIX: &str = "https://avatars.githubusercontent.com/";
/// Cuántas personas se muestran.
const MAX_CONTRIBUTORS: usize = 10;
/// Tamaño de la imagen que se pide, en píxeles.
const AVATAR_SIZE: u32 = 96;
const MAX_AVATAR_BYTES: usize = 256 * 1024;
const TIMEOUT: Duration = Duration::from_secs(10);

/// Implementa [`ContributorSource`] contra GitHub.
pub struct GithubContributors {
    client: Client,
}

impl GithubContributors {
    /// Crea el cliente HTTP.
    ///
    /// # Errors
    ///
    /// Si no se puede preparar TLS.
    pub fn new() -> Result<Self, UpdateError> {
        let client = Client::builder()
            .redirect(Policy::none())
            .timeout(TIMEOUT)
            .user_agent(crate::USER_AGENT)
            .build()
            .map_err(|error| UpdateError::Unreachable(error.to_string()))?;
        Ok(Self { client })
    }

    async fn get(&self, url: &str, limit: usize) -> Result<Vec<u8>, UpdateError> {
        let unreachable = |error: reqwest::Error| UpdateError::Unreachable(error.to_string());
        let response = self.client.get(url).send().await.map_err(unreachable)?;
        match response.status() {
            StatusCode::OK => {}
            status => return Err(UpdateError::Rejected(status.as_u16())),
        }
        let body = response.bytes().await.map_err(unreachable)?;
        if body.len() > limit {
            return Err(UpdateError::Unusable);
        }
        Ok(body.to_vec())
    }

    async fn fetch(&self) -> Result<Vec<Contributor>, UpdateError> {
        let list = self.get(CONTRIBUTORS_URL, 512 * 1024).await?;
        let mut people = parse(&list)?;
        for (person, avatar_url) in &mut people {
            // Sin imagen se muestran las iniciales: un fallo aquí no quita a la persona de la lista.
            if let Ok(bytes) = self.get(avatar_url, MAX_AVATAR_BYTES).await
                && let Some(format) = sniff(&bytes)
            {
                person.avatar = Some(ContributorAvatar {
                    format,
                    bytes: Arc::from(bytes),
                });
            }
        }
        Ok(people.into_iter().map(|(person, _)| person).collect())
    }
}

impl ContributorSource for GithubContributors {
    fn contributors(&self) -> ContributorsFuture<'_> {
        Box::pin(self.fetch())
    }
}

/// Las personas de la respuesta, cada una con la dirección de su imagen. Se descartan los bots y todo lo que no sea una
/// cuenta de usuario con un nombre válido.
fn parse(body: &[u8]) -> Result<Vec<(Contributor, String)>, UpdateError> {
    let json: serde_json::Value =
        serde_json::from_slice(body).map_err(|_| UpdateError::Unusable)?;
    let list = json.as_array().ok_or(UpdateError::Unusable)?;
    Ok(list
        .iter()
        .filter(|entry| entry["type"] == "User")
        .filter_map(|entry| {
            let login = entry["login"].as_str().filter(|login| valid_login(login))?;
            let avatar = entry["avatar_url"]
                .as_str()
                .filter(|url| url.starts_with(AVATAR_PREFIX))?;
            let separator = if avatar.contains('?') { '&' } else { '?' };
            Some((
                Contributor {
                    login: login.to_owned(),
                    page: format!("{PROFILE_PREFIX}{login}"),
                    avatar: None,
                },
                format!("{avatar}{separator}s={AVATAR_SIZE}"),
            ))
        })
        .take(MAX_CONTRIBUTORS)
        .collect())
}

/// Un usuario de GitHub: hasta 39 letras, cifras o guiones.
fn valid_login(login: &str) -> bool {
    !login.is_empty()
        && login.len() <= 39
        && login
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

/// El formato de una imagen por sus primeros bytes; `None` si no es una que se pueda mostrar.
fn sniff(bytes: &[u8]) -> Option<AvatarFormat> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(AvatarFormat::Png)
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(AvatarFormat::Jpeg)
    } else if bytes.starts_with(b"GIF8") {
        Some(AvatarFormat::Gif)
    } else if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(AvatarFormat::Webp)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_quedan_las_cuentas_de_usuario_con_nombre_valido() {
        let body = serde_json::json!([
            {"login": "Andro2k", "type": "User", "avatar_url": "https://avatars.githubusercontent.com/u/1?v=4"},
            {"login": "dependabot[bot]", "type": "Bot", "avatar_url": "https://avatars.githubusercontent.com/u/2?v=4"},
            {"login": "mala/ruta", "type": "User", "avatar_url": "https://avatars.githubusercontent.com/u/3?v=4"},
            {"login": "ajena", "type": "User", "avatar_url": "https://example.com/a.png"},
        ]);
        let people = parse(body.to_string().as_bytes()).unwrap();
        assert_eq!(people.len(), 1);
        let (person, avatar) = &people[0];
        assert_eq!(person.login, "Andro2k");
        assert_eq!(person.page, "https://github.com/Andro2k");
        assert_eq!(avatar, "https://avatars.githubusercontent.com/u/1?v=4&s=96");
    }

    #[test]
    fn una_respuesta_que_no_es_una_lista_no_sirve() {
        assert_eq!(parse(b"{}"), Err(UpdateError::Unusable));
        assert_eq!(parse(b"no es json"), Err(UpdateError::Unusable));
    }

    #[test]
    fn reconoce_el_formato_por_los_primeros_bytes() {
        assert_eq!(sniff(b"\x89PNG\r\n\x1a\nxxxx"), Some(AvatarFormat::Png));
        assert_eq!(sniff(&[0xFF, 0xD8, 0xFF, 0xE0]), Some(AvatarFormat::Jpeg));
        assert_eq!(sniff(b"GIF89a"), Some(AvatarFormat::Gif));
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some(AvatarFormat::Webp));
        assert_eq!(sniff(b"<html>"), None);
    }
}
