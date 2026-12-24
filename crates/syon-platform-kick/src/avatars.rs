use crate::{api::KickApi, error::ApiError, session::TokenManager};
use std::sync::Arc;
use syon_app::{
    AvatarDirectory, AvatarLookupError, AvatarLookupFuture, AvatarUrl, MAX_LOOKUP_BATCH,
    is_trusted_avatar_url,
};
use syon_domain::Platform;

const PLATFORM: Platform = Platform::Kick;

/// Averigua los avatares de usuarios de Kick (`GET /public/v1/users?id=..`) con la sesión de un [`TokenManager`] ya
/// iniciada. Usa el permiso `user:read`, que SYON pide desde el primer inicio de sesión. Nunca registra los tokens.
pub struct KickAvatarDirectory {
    api: KickApi,
    tokens: Arc<TokenManager>,
}

impl KickAvatarDirectory {
    /// Crea el directorio con la sesión de `tokens`.
    pub fn new(tokens: Arc<TokenManager>) -> Result<Self, ApiError> {
        Ok(Self::with_api(KickApi::new()?, tokens))
    }

    pub(crate) fn with_api(api: KickApi, tokens: Arc<TokenManager>) -> Self {
        Self { api, tokens }
    }

    async fn lookup_inner(&self, user_ids: &[String]) -> Result<Vec<AvatarUrl>, AvatarLookupError> {
        let asked = batch(user_ids);
        if asked.is_empty() {
            return Ok(Vec::new());
        }
        let token = self
            .tokens
            .access_token()
            .await
            .map_err(|error| AvatarLookupError::Failed(error.to_string()))?;
        let found = match self.api.user_avatars(&token, &asked).await {
            Ok(found) => found,
            Err(ApiError::Unauthorized) => {
                let token = self
                    .tokens
                    .force_refresh()
                    .await
                    .map_err(|error| AvatarLookupError::Failed(error.to_string()))?;
                self.api
                    .user_avatars(&token, &asked)
                    .await
                    .map_err(map_api_error)?
            }
            Err(error) => return Err(map_api_error(error)),
        };
        Ok(trusted(found, &asked))
    }
}

impl AvatarDirectory for KickAvatarDirectory {
    fn platform(&self) -> Platform {
        PLATFORM
    }

    fn lookup<'a>(&'a self, user_ids: &'a [String]) -> AvatarLookupFuture<'a> {
        Box::pin(self.lookup_inner(user_ids))
    }
}

/// Solo los identificadores numéricos, hasta el tamaño del lote: los de las dos plataformas lo son y la API rechaza
/// el resto.
fn batch(user_ids: &[String]) -> Vec<String> {
    user_ids
        .iter()
        .filter(|id| id.parse::<u64>().is_ok())
        .take(MAX_LOOKUP_BATCH)
        .cloned()
        .collect()
}

/// Se queda con los avatares pedidos y con dirección de confianza.
fn trusted(found: Vec<(String, String)>, asked: &[String]) -> Vec<AvatarUrl> {
    found
        .into_iter()
        .filter(|(id, url)| {
            let trusted = is_trusted_avatar_url(PLATFORM, url);
            if !trusted {
                log::warn!("avatares: dirección de foto no admitida: {url}");
            }
            trusted && asked.contains(id)
        })
        .map(|(user_id, url)| AvatarUrl { user_id, url })
        .collect()
}

fn map_api_error(error: ApiError) -> AvatarLookupError {
    match error {
        ApiError::Unauthorized | ApiError::Rejected { status: 401 | 403, .. } => {
            AvatarLookupError::Failed(
                "Kick no dejó consultar usuarios: vuelve a iniciar sesión con `syon login kick` para darle a SYON \
                 el permiso user:read"
                    .to_owned(),
            )
        }
        ApiError::Rejected { .. } | ApiError::Network(_) | ApiError::Unreadable(_) => {
            AvatarLookupError::Failed(error.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{fake_server, restored_tokens};

    async fn build(base_url: &str, token: &str) -> KickAvatarDirectory {
        let tokens = restored_tokens(base_url, token).await;
        KickAvatarDirectory::with_api(KickApi::for_tests(base_url), tokens)
    }

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|id| (*id).to_owned()).collect()
    }

    const USERS: &str = r#"{"data":[
        {"user_id":1,"profile_picture":"https://files.kick.com/images/a.webp"},
        {"user_id":2,"profile_picture":"https://evil.example/x.png"},
        {"user_id":3},
        {"user_id":4,"profile_picture":""},
        {"user_id":99,"profile_picture":"https://files.kick.com/images/no-pedido.webp"},
        {"profile_picture":"https://files.kick.com/images/sin-id.webp"}
    ],"message":"ok"}"#;

    #[tokio::test]
    async fn devuelve_solo_los_pedidos_con_foto_y_direccion_de_confianza() {
        let server = fake_server(vec![(200, USERS)]).await;
        let directory = build(&server.url(), "tok-kick").await;
        let found = directory.lookup(&ids(&["1", "2", "3", "4"])).await.unwrap();

        assert_eq!(
            found,
            [AvatarUrl {
                user_id: "1".to_owned(),
                url: "https://files.kick.com/images/a.webp".to_owned()
            }]
        );
        let requests = server.requests();
        assert_eq!(requests.len(), 1);
        assert!(
            requests[0].starts_with("GET /users?id=1&id=2&id=3&id=4 "),
            "{}",
            requests[0]
        );
        assert!(
            requests[0]
                .to_ascii_lowercase()
                .contains("authorization: bearer tok-kick")
        );
        assert_eq!(directory.platform(), Platform::Kick);
    }

    #[tokio::test]
    async fn sin_ids_validos_no_pregunta_nada() {
        let server = fake_server(vec![(200, USERS)]).await;
        let directory = build(&server.url(), "tok-kick").await;
        assert!(directory.lookup(&[]).await.unwrap().is_empty());
        assert!(
            directory
                .lookup(&ids(&["ana", "1;2", ""]))
                .await
                .unwrap()
                .is_empty()
        );
        assert!(server.requests().is_empty());
    }

    #[tokio::test]
    async fn pide_como_mucho_un_lote() {
        let server = fake_server(vec![(200, r#"{"data":[]}"#)]).await;
        let directory = build(&server.url(), "tok-kick").await;
        let many: Vec<String> = (1..=MAX_LOOKUP_BATCH + 20).map(|n| n.to_string()).collect();
        directory.lookup(&many).await.unwrap();
        let request = &server.requests()[0];
        assert_eq!(
            request.matches("id=").count(),
            MAX_LOOKUP_BATCH,
            "{request}"
        );
    }

    #[tokio::test]
    async fn un_403_pide_volver_a_iniciar_sesion_sin_filtrar_el_token() {
        let server = fake_server(vec![(403, r#"{"message":"forbidden"}"#)]).await;
        let directory = build(&server.url(), "tok-secreto").await;
        let error = directory.lookup(&ids(&["1"])).await.unwrap_err();
        let text = error.to_string();
        assert!(text.contains("syon login kick"), "{text}");
        assert!(!text.contains("tok-secreto"), "{text}");
    }
}
