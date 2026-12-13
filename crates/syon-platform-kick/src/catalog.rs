use crate::{api::KickApi, error::ApiError, session::TokenManager};
use std::sync::Arc;
use syon_app::{
    CatalogError, CatalogFuture, CreateFuture, NewReward, PlatformReward, RewardCatalog,
    sort_rewards,
};
use syon_domain::Platform;

/// Lista las recompensas de puntos del canal de Kick (`GET /public/v1/channels/rewards`) con la sesión de un
/// [`TokenManager`] ya iniciada. Necesita el permiso `channel:rewards:read`, que SYON pide al iniciar sesión;
/// una sesión guardada antes de pedirlo recibe un 403 y se le indica que vuelva a iniciar sesión.
///
/// Nunca registra los tokens.
pub struct KickRewardCatalog {
    api: KickApi,
    tokens: Arc<TokenManager>,
}

impl KickRewardCatalog {
    /// Crea el catálogo con la sesión de `tokens`.
    pub fn new(tokens: Arc<TokenManager>) -> Result<Self, ApiError> {
        Ok(Self::with_api(KickApi::new()?, tokens))
    }

    pub(crate) fn with_api(api: KickApi, tokens: Arc<TokenManager>) -> Self {
        Self { api, tokens }
    }

    async fn refresh(&self) -> Result<String, CatalogError> {
        self.tokens
            .force_refresh()
            .await
            .map_err(|error| CatalogError::Failed(error.to_string()))
    }

    async fn list_inner(&self) -> Result<Vec<PlatformReward>, CatalogError> {
        let token = self
            .tokens
            .access_token()
            .await
            .map_err(|error| CatalogError::Failed(error.to_string()))?;
        let mut rewards = match self.api.channel_rewards(&token).await {
            Ok(rewards) => rewards,
            Err(ApiError::Unauthorized) => {
                let token = self.refresh().await?;
                self.api
                    .channel_rewards(&token)
                    .await
                    .map_err(map_api_error)?
            }
            Err(error) => return Err(map_api_error(error)),
        };
        sort_rewards(&mut rewards);
        log::info!("kick: {} recompensas de puntos leídas", rewards.len());
        Ok(rewards)
    }
    async fn save_inner(&self, id: Option<&str>, reward: &NewReward) -> Result<(), String> {
        let mut token = self
            .tokens
            .access_token()
            .await
            .map_err(|error| error.to_string())?;
        let mut result = self.api.save_reward(&token, id, reward).await;
        if matches!(result, Err(ApiError::Unauthorized)) {
            token = self.refresh().await.map_err(|error| error.to_string())?;
            result = self.api.save_reward(&token, id, reward).await;
        }
        result.map_err(|error| match error {
            ApiError::Unauthorized | ApiError::Rejected { status: 401, .. } => "Kick no dejó guardar la \
                 recompensa: vuelve a iniciar sesión con `syon login kick` (permiso channel:rewards:write)"
                .to_owned(),
            ApiError::Rejected { status: 403, body } if id.is_some() => format!(
                "Kick respondió 403: {body} (solo deja editar las recompensas creadas desde SYON; el resto se \
                 edita en su web)"
            ),
            other => format!("Kick no guardó la recompensa: {other}"),
        })
    }
}

impl RewardCatalog for KickRewardCatalog {
    fn platform(&self) -> Platform {
        Platform::Kick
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
        ApiError::Unauthorized | ApiError::Rejected { status: 401 | 403, .. } => {
            CatalogError::MissingPermission(
                "Kick no dejó leer las recompensas: vuelve a iniciar sesión con `syon login kick` para \
                 darle a SYON el permiso channel:rewards:read"
                    .to_owned(),
            )
        }
        ApiError::Rejected { .. } | ApiError::Network(_) | ApiError::Unreadable(_) => {
            CatalogError::Failed(error.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{fake_server, restored_tokens};

    async fn build(base_url: &str, token: &str) -> KickRewardCatalog {
        let tokens = restored_tokens(base_url, token).await;
        KickRewardCatalog::with_api(KickApi::for_tests(base_url), tokens)
    }

    const LIST: &str = r#"{"data":[
        {"id":"b","title":"baile","cost":500,"is_enabled":true},
        {"id":7,"title":"Agua","cost":100,"is_enabled":false},
        {"id":"c","title":"  "},
        {"title":"sin id"},
        {"id":"","title":"id vacío"},
        {"id":"d","title":"Sin coste ni estado"}
    ],"message":"ok"}"#;

    #[tokio::test]
    async fn lista_ordenada_acepta_ids_numericos_e_ignora_lo_incompleto() {
        let server = fake_server(vec![(200, LIST)]).await;
        let catalog = build(&server.url(), "tok-kick").await;
        let rewards = catalog.list().await.unwrap();

        let summary: Vec<(&str, &str, Option<u64>, bool)> = rewards
            .iter()
            .map(|r| (r.id.as_str(), r.title.as_str(), r.cost, r.enabled))
            .collect();
        assert_eq!(
            summary,
            [
                ("7", "Agua", Some(100), false),
                ("b", "baile", Some(500), true),
                ("d", "Sin coste ni estado", None, true),
            ]
        );
        let requests = server.requests();
        assert_eq!(requests.len(), 1);
        assert!(requests[0].starts_with("GET /channels/rewards "));
        assert!(
            requests[0]
                .to_ascii_lowercase()
                .contains("authorization: bearer tok-kick")
        );
        assert_eq!(catalog.platform(), Platform::Kick);
    }

    #[tokio::test]
    async fn un_403_pide_volver_a_iniciar_sesion_sin_filtrar_el_token() {
        let server = fake_server(vec![(403, r#"{"message":"missing scope"}"#)]).await;
        let catalog = build(&server.url(), "tok-secreto").await;
        let error = catalog.list().await.unwrap_err();
        assert!(
            matches!(&error, CatalogError::MissingPermission(text) if text.contains("syon login kick")),
            "{error}"
        );
        assert!(!error.to_string().contains("tok-secreto"));
    }

    #[tokio::test]
    async fn renueva_el_token_si_kick_responde_401() {
        let refreshed = r#"{"access_token":"tok-nuevo","refresh_token":"rt-1","expires_in":3600,"scope":"user:read channel:read chat:write channel:rewards:read"}"#;
        let server = fake_server(vec![(401, "x"), (200, refreshed), (200, LIST)]).await;
        let catalog = build(&server.url(), "tok-viejo").await;
        assert_eq!(catalog.list().await.unwrap().len(), 3);
        let requests = server.requests();
        assert!(requests[1].starts_with("POST /oauth/token "));
        assert!(
            requests[2]
                .to_ascii_lowercase()
                .contains("authorization: bearer tok-nuevo")
        );
    }

    #[tokio::test]
    async fn una_respuesta_sin_data_es_un_error_y_un_canal_sin_recompensas_una_lista_vacia() {
        let server = fake_server(vec![(200, r#"{"message":"raro"}"#)]).await;
        let catalog = build(&server.url(), "t").await;
        assert!(matches!(
            catalog.list().await.unwrap_err(),
            CatalogError::Failed(_)
        ));

        let server = fake_server(vec![(200, r#"{"data":[]}"#)]).await;
        let catalog = build(&server.url(), "t").await;
        assert!(catalog.list().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn un_error_del_servidor_no_se_confunde_con_falta_de_permiso() {
        let server = fake_server(vec![(500, "boom")]).await;
        let catalog = build(&server.url(), "t").await;
        let error = catalog.list().await.unwrap_err();
        assert!(
            matches!(&error, CatalogError::Failed(text) if text.contains("500")),
            "{error}"
        );
    }

    #[tokio::test]
    async fn un_403_al_editar_explica_que_kick_limita_que_recompensas_se_editan() {
        let server = fake_server(vec![(403, r#"{"message":"forbidden"}"#)]).await;
        let catalog = build(&server.url(), "tok-secreto").await;
        let reward = NewReward {
            title: "Baile".to_owned(),
            cost: 100,
            description: String::new(),
            requires_input: false,
            color: String::new(),
        };
        let error = catalog.update("abc", &reward).await.unwrap_err();
        assert!(error.contains("creadas desde SYON"), "{error}");
        assert!(!error.contains("tok-secreto"));
        assert!(server.requests()[0].starts_with("PATCH /channels/rewards/abc "));
    }
}
