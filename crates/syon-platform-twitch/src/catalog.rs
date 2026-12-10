use crate::{api::TwitchApi, error::ApiError, session::TokenManager};
use std::sync::Arc;
use syon_app::{CatalogError, CatalogFuture, CreateFuture, NewReward, RewardCatalog, sort_rewards};
use syon_domain::Platform;
use tokio::sync::Mutex;

/// Lista las recompensas de puntos del canal de Twitch (`GET /helix/channel_points/custom_rewards`) con el
/// [`TokenManager`] compartido con el conector. Usa el permiso `channel:read:redemptions`, que SYON ya pide
/// para recibir los canjes.
///
/// Resuelve el `user_id` de quien autorizó la sesión en la primera consulta y lo reutiliza. Nunca registra
/// los tokens.
pub struct TwitchRewardCatalog {
    api: TwitchApi,
    tokens: Arc<TokenManager>,
    user_id: Mutex<Option<String>>,
}

impl TwitchRewardCatalog {
    /// Crea el catálogo para la aplicación configurada en `tokens`.
    pub fn new(tokens: Arc<TokenManager>) -> Result<Self, ApiError> {
        let api = TwitchApi::new(tokens.client_id())?;
        Ok(Self::with_api(api, tokens))
    }

    pub(crate) fn with_api(api: TwitchApi, tokens: Arc<TokenManager>) -> Self {
        Self {
            api,
            tokens,
            user_id: Mutex::new(None),
        }
    }

    async fn resolve_user_id(&self, token: &mut String) -> Result<String, CatalogError> {
        let mut cached = self.user_id.lock().await;
        if let Some(id) = cached.as_ref() {
            return Ok(id.clone());
        }
        let info = match self.api.validate(token).await {
            Ok(info) => info,
            Err(ApiError::Unauthorized) => {
                *token = self.refresh().await?;
                self.api.validate(token).await.map_err(map_api_error)?
            }
            Err(error) => return Err(map_api_error(error)),
        };
        *cached = Some(info.user_id.clone());
        Ok(info.user_id)
    }

    async fn refresh(&self) -> Result<String, CatalogError> {
        self.tokens
            .force_refresh()
            .await
            .map_err(|error| CatalogError::Failed(error.to_string()))
    }

    async fn list_inner(&self) -> Result<Vec<syon_app::PlatformReward>, CatalogError> {
        let mut token = self
            .tokens
            .access_token()
            .await
            .map_err(|error| CatalogError::Failed(error.to_string()))?;
        let user_id = self.resolve_user_id(&mut token).await?;
        let mut rewards = match self.api.custom_rewards(&token, &user_id).await {
            Ok(rewards) => rewards,
            Err(ApiError::Unauthorized) => {
                token = self.refresh().await?;
                self.api
                    .custom_rewards(&token, &user_id)
                    .await
                    .map_err(map_api_error)?
            }
            Err(error) => return Err(map_api_error(error)),
        };
        // Si no se puede saber cuáles son de SYON, se dejan editables y Twitch responderá al guardar.
        if let Ok(ids) = self.api.manageable_reward_ids(&token, &user_id).await {
            for reward in &mut rewards {
                reward.editable = ids.contains(&reward.id);
            }
        }
        sort_rewards(&mut rewards);
        log::info!("twitch: {} recompensas de puntos leídas", rewards.len());
        Ok(rewards)
    }
    async fn save_inner(&self, id: Option<&str>, reward: &NewReward) -> Result<(), String> {
        let mut token = self
            .tokens
            .access_token()
            .await
            .map_err(|error| error.to_string())?;
        let user_id = self
            .resolve_user_id(&mut token)
            .await
            .map_err(|error| error.to_string())?;
        let mut result = self.api.save_reward(&token, &user_id, id, reward).await;
        if matches!(result, Err(ApiError::Unauthorized)) {
            token = self.refresh().await.map_err(|error| error.to_string())?;
            result = self.api.save_reward(&token, &user_id, id, reward).await;
        }
        result.map_err(|error| match error {
            ApiError::Unauthorized | ApiError::Rejected { status: 401, .. } => "Twitch no dejó guardar la \
                 recompensa: vuelve a iniciar sesión con `syon login twitch` (permiso channel:manage:redemptions)"
                .to_owned(),
            other => format!("Twitch no guardó la recompensa: {other}"),
        })
    }
}

impl RewardCatalog for TwitchRewardCatalog {
    fn platform(&self) -> Platform {
        Platform::Twitch
    }

    fn list<'a>(&'a self) -> CatalogFuture<'a> {
        Box::pin(self.list_inner())
    }

    fn create<'a>(&'a self, reward: &'a NewReward) -> CreateFuture<'a> {
        Box::pin(self.save_inner(None, reward))
    }

    fn update<'a>(&'a self, id: &'a str, reward: &'a NewReward) -> CreateFuture<'a> {
        Box::pin(self.save_inner(Some(id), reward))
    }
}

fn map_api_error(error: ApiError) -> CatalogError {
    match error {
        // Con un token sin el permiso, Twitch también responde 401.
        ApiError::Unauthorized => CatalogError::MissingPermission(
            "Twitch rechazó la sesión para leer las recompensas: vuelve a iniciar sesión con `syon login twitch` \
             (hace falta el permiso channel:read:redemptions)"
                .to_owned(),
        ),
        ApiError::Rejected { status: 403, body } => CatalogError::Failed(format!(
            "Twitch respondió 403: {body} (las recompensas de puntos solo existen en canales afiliados o socios)"
        )),
        ApiError::Rejected { .. } | ApiError::Network(_) | ApiError::Unreadable(_) => {
            CatalogError::Failed(error.to_string())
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

    const VALID: &str = r#"{"client_id":"cid-app","login":"ana","scopes":["channel:read:redemptions"],"user_id":"141981764","expires_in":3600}"#;

    async fn build(base_url: &str, token: &str) -> TwitchRewardCatalog {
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
        TwitchRewardCatalog::with_api(TwitchApi::for_tests("cid-app", base_url), Arc::new(tokens))
    }

    const LIST: &str = r#"{"data":[
        {"id":"r2","title":"baile","cost":500,"is_enabled":true},
        {"id":"r1","title":"Agua","cost":100,"is_enabled":false},
        {"id":"r3","title":"   ","cost":1},
        {"title":"sin id","cost":1},
        {"id":"r4","title":"Sin coste ni estado"}
    ]}"#;

    #[tokio::test]
    async fn lista_ordenada_con_coste_y_estado_y_pide_las_del_canal_del_usuario() {
        let server = fake_server(vec![(200, VALID), (200, LIST)]).await;
        let catalog = build(&server.url(), "tok-secreto").await;
        let rewards = catalog.list().await.unwrap();

        let summary: Vec<(&str, &str, Option<u64>, bool)> = rewards
            .iter()
            .map(|r| (r.id.as_str(), r.title.as_str(), r.cost, r.enabled))
            .collect();
        assert_eq!(
            summary,
            [
                ("r1", "Agua", Some(100), false),
                ("r2", "baile", Some(500), true),
                ("r4", "Sin coste ni estado", None, true),
            ],
            "las entradas sin id o sin título se ignoran"
        );

        let requests = server.requests();
        assert!(requests[0].starts_with("GET /oauth2/validate "));
        assert!(
            requests[1]
                .starts_with("GET /helix/channel_points/custom_rewards?broadcaster_id=141981764 ")
        );
        let lower = requests[1].to_ascii_lowercase();
        assert!(lower.contains("authorization: bearer tok-secreto"));
        assert!(lower.contains("client-id: cid-app"));
        assert_eq!(catalog.platform(), Platform::Twitch);
    }

    #[tokio::test]
    async fn reutiliza_el_user_id_en_la_segunda_consulta() {
        // Cada consulta pide la lista y después cuáles puede editar SYON.
        let server = fake_server(vec![
            (200, VALID),
            (200, LIST),
            (200, LIST),
            (200, LIST),
            (200, LIST),
        ])
        .await;
        let catalog = build(&server.url(), "tok").await;
        catalog.list().await.unwrap();
        catalog.list().await.unwrap();
        let validations = server
            .requests()
            .iter()
            .filter(|r| r.starts_with("GET /oauth2/validate "))
            .count();
        assert_eq!(validations, 1);
    }

    #[tokio::test]
    async fn renueva_el_token_si_twitch_responde_401() {
        let refreshed = r#"{"access_token":"tok-nuevo","refresh_token":"rt-1","expires_in":3600,"scope":["channel:read:redemptions"]}"#;
        let server = fake_server(vec![
            (200, VALID),
            (401, "unauthorized"),
            (200, refreshed),
            (200, LIST),
        ])
        .await;
        let catalog = build(&server.url(), "tok-viejo").await;
        assert_eq!(catalog.list().await.unwrap().len(), 3);
        let requests = server.requests();
        assert!(requests[2].starts_with("POST /oauth2/token "));
        assert!(
            requests[3]
                .to_ascii_lowercase()
                .contains("authorization: bearer tok-nuevo")
        );
    }

    #[tokio::test]
    async fn un_401_que_persiste_pide_volver_a_iniciar_sesion() {
        let refreshed =
            r#"{"access_token":"tok-nuevo","refresh_token":"rt-1","expires_in":3600,"scope":[]}"#;
        let server =
            fake_server(vec![(200, VALID), (401, "x"), (200, refreshed), (401, "x")]).await;
        let catalog = build(&server.url(), "tok").await;
        let error = catalog.list().await.unwrap_err();
        assert!(
            matches!(&error, CatalogError::MissingPermission(text) if text.contains("syon login twitch")),
            "{error}"
        );
    }

    #[tokio::test]
    async fn un_403_explica_que_hace_falta_ser_afiliado_y_no_filtra_el_token() {
        let server = fake_server(vec![
            (200, VALID),
            (
                403,
                r#"{"error":"Forbidden","status":403,"message":"The broadcaster must have partner or affiliate status."}"#,
            ),
        ])
        .await;
        let catalog = build(&server.url(), "tok-secreto").await;
        let error = catalog.list().await.unwrap_err();
        let text = error.to_string();
        assert!(text.contains("403") && text.contains("afiliados"), "{text}");
        assert!(!text.contains("tok-secreto"));
    }

    #[tokio::test]
    async fn una_respuesta_sin_data_es_un_error_y_no_una_lista_vacia() {
        let server = fake_server(vec![(200, VALID), (200, r#"{"algo":"raro"}"#)]).await;
        let catalog = build(&server.url(), "tok").await;
        let error = catalog.list().await.unwrap_err();
        assert!(matches!(error, CatalogError::Failed(_)), "{error}");

        let server = fake_server(vec![(200, VALID), (200, r#"{"data":[]}"#)]).await;
        let catalog = build(&server.url(), "tok").await;
        assert!(
            catalog.list().await.unwrap().is_empty(),
            "un canal sin recompensas es una lista vacía legítima"
        );
    }
}
