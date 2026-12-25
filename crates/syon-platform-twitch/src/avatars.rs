use crate::{api::TwitchApi, error::ApiError, session::TokenManager};
use std::sync::Arc;
use syon_app::{
    AvatarDirectory, AvatarLookupError, AvatarLookupFuture, AvatarUrl, MAX_LOOKUP_BATCH,
    is_trusted_avatar_url,
};
use syon_domain::Platform;

const PLATFORM: Platform = Platform::Twitch;

/// Averigua los avatares de usuarios de Twitch (`GET /helix/users?id=..`) con el [`TokenManager`] compartido con el
/// conector. Sirve cualquier token de usuario, así que no pide permisos nuevos. Nunca registra los tokens.
pub struct TwitchAvatarDirectory {
    api: TwitchApi,
    tokens: Arc<TokenManager>,
}

impl TwitchAvatarDirectory {
    /// Crea el directorio para la aplicación configurada en `tokens`.
    pub fn new(tokens: Arc<TokenManager>) -> Result<Self, ApiError> {
        let api = TwitchApi::new(tokens.client_id())?;
        Ok(Self::with_api(api, tokens))
    }

    pub(crate) fn with_api(api: TwitchApi, tokens: Arc<TokenManager>) -> Self {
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

impl AvatarDirectory for TwitchAvatarDirectory {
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
        ApiError::Unauthorized => AvatarLookupError::Failed(
            "Twitch rechazó la sesión al consultar usuarios: vuelve a iniciar sesión con `syon login twitch`"
                .to_owned(),
        ),
        ApiError::Rejected { .. } | ApiError::Network(_) | ApiError::Unreadable(_) => {
            AvatarLookupError::Failed(error.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        OAuthClient, TwitchAppConfig,
        test_support::{fake_server, free_port},
    };
    use std::sync::Mutex as StdMutex;
    use syon_app::{CredentialError, CredentialStore, Credentials};
    use syon_domain::Timestamp;

    struct MemoryStore(StdMutex<Option<Credentials>>);

    impl CredentialStore for MemoryStore {
        fn load(&self, _platform: Platform) -> Result<Option<Credentials>, CredentialError> {
            Ok(self.0.lock().unwrap().clone())
        }

        fn save(
            &self,
            _platform: Platform,
            credentials: &Credentials,
        ) -> Result<(), CredentialError> {
            *self.0.lock().unwrap() = Some(credentials.clone());
            Ok(())
        }

        fn clear(&self, _platform: Platform) -> Result<(), CredentialError> {
            *self.0.lock().unwrap() = None;
            Ok(())
        }
    }

    async fn build(base_url: &str, token: &str) -> TwitchAvatarDirectory {
        let mut config = TwitchAppConfig::new("cid-app", "secret-app");
        config.redirect_uri = format!("http://127.0.0.1:{}/auth/callback", free_port());
        let oauth = OAuthClient::for_tests(config, format!("{base_url}/oauth2/token"));
        let credentials = Credentials {
            access_token: token.to_owned(),
            refresh_token: Some("rt-0".to_owned()),
            expires_at: Some(Timestamp::from_unix_ms(4_000_000_000_000)),
            scopes: crate::DEFAULT_SCOPES
                .iter()
                .map(|&s| s.to_owned())
                .collect(),
        };
        let store = Arc::new(MemoryStore(StdMutex::new(Some(credentials))));
        let (tokens, _) = TokenManager::start(oauth, store, |_| {}).await.unwrap();
        TwitchAvatarDirectory::with_api(TwitchApi::for_tests("cid-app", base_url), Arc::new(tokens))
    }

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|id| (*id).to_owned()).collect()
    }

    const USERS: &str = r#"{"data":[
        {"id":"141981764","profile_image_url":"https://static-cdn.jtvnw.net/jtv_user_pictures/a-profile_image-300x300.png"},
        {"id":"2","profile_image_url":"https://evil.example/x.png"},
        {"id":"3","profile_image_url":""},
        {"id":"4"},
        {"id":"99","profile_image_url":"https://static-cdn.jtvnw.net/jtv_user_pictures/no-pedido.png"},
        {"profile_image_url":"https://static-cdn.jtvnw.net/jtv_user_pictures/sin-id.png"}
    ]}"#;

    #[tokio::test]
    async fn devuelve_solo_los_pedidos_con_foto_y_direccion_de_confianza() {
        let server = fake_server(vec![(200, USERS)]).await;
        let directory = build(&server.url(), "tok-twitch").await;
        let found = directory
            .lookup(&ids(&["141981764", "2", "3", "4"]))
            .await
            .unwrap();

        assert_eq!(
            found,
            [AvatarUrl {
                user_id: "141981764".to_owned(),
                url: "https://static-cdn.jtvnw.net/jtv_user_pictures/a-profile_image-300x300.png"
                    .to_owned()
            }]
        );
        let requests = server.requests();
        assert_eq!(requests.len(), 1);
        assert!(
            requests[0].starts_with("GET /helix/users?id=141981764&id=2&id=3&id=4 "),
            "{}",
            requests[0]
        );
        let lower = requests[0].to_ascii_lowercase();
        assert!(lower.contains("authorization: bearer tok-twitch"));
        assert!(lower.contains("client-id: cid-app"));
        assert_eq!(directory.platform(), Platform::Twitch);
    }

    #[tokio::test]
    async fn sin_ids_validos_no_pregunta_nada() {
        let server = fake_server(vec![(200, USERS)]).await;
        let directory = build(&server.url(), "tok-twitch").await;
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
        let directory = build(&server.url(), "tok-twitch").await;
        let many: Vec<String> = (1..=MAX_LOOKUP_BATCH + 20).map(|n| n.to_string()).collect();
        directory.lookup(&many).await.unwrap();
        let request = &server.requests()[0];
        assert_eq!(
            request.matches("id=").count(),
            MAX_LOOKUP_BATCH,
            "{request}"
        );
    }
}
