use crate::error::ApiError;
use reqwest::{Client, RequestBuilder, Response, StatusCode};
use serde_json::{Value, json};
use std::time::Duration;
use syon_app::{NewReward, PlatformReward};

const API_BASE: &str = "https://api.kick.com/public/v1";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// Caracteres del cuerpo de una respuesta de error que se conservan en el mensaje.
const BODY_PREVIEW_CHARS: usize = 200;

/// Respuesta de Kick al enviar un mensaje de chat (`POST /chat`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentChat {
    /// Identificador del mensaje si Kick lo incluye.
    pub message_id: Option<String>,
    /// Si Kick aceptó el mensaje.
    pub is_sent: bool,
}

/// Canal de Kick al que pertenece el token OAuth (`GET /channels` sin parámetros).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthenticatedChannel {
    /// Identificador numérico del canal (`broadcaster_user_id`).
    pub broadcaster_user_id: u64,
    /// Nombre canónico del canal en la URL (`kick.com/<slug>`).
    pub slug: String,
}

/// Identidad completa de la cuenta que autorizó el token OAuth (`GET /users` y `GET /channels`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthenticatedIdentity {
    /// Identificador numérico del usuario (`user_id`).
    pub user_id: u64,
    /// Identificador numérico del canal (`broadcaster_user_id`).
    pub broadcaster_user_id: u64,
    /// Nombre canónico del canal en la URL (`kick.com/<slug>`).
    pub slug: String,
}

/// Cliente mínimo de la API pública oficial de Kick (`api.kick.com/public/v1`).
#[derive(Clone)]
pub struct KickApi {
    http: Client,
    base_url: String,
}

impl KickApi {
    /// Crea el cliente HTTP con el tiempo de espera por defecto.
    pub fn new() -> Result<Self, ApiError> {
        let http = Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .build()
            .map_err(|error| ApiError::Network(error.to_string()))?;
        Ok(Self {
            http,
            base_url: API_BASE.to_owned(),
        })
    }

    /// Consulta el `broadcaster_user_id` de un canal por su `slug` (`GET /channels?slug=`).
    pub async fn channel_broadcaster_id(&self, token: &str, slug: &str) -> Result<u64, ApiError> {
        let request = self
            .http
            .get(format!("{}/channels", self.base_url))
            .bearer_auth(token)
            .query(&[("slug", slug)]);
        let response = read_json(request).await?;
        let first = response["data"]
            .as_array()
            .and_then(|items| items.first())
            .ok_or_else(|| ApiError::Unreadable("falta data[0] en /channels de Kick".into()))?;
        first["broadcaster_user_id"]
            .as_u64()
            .ok_or_else(|| ApiError::Unreadable("falta broadcaster_user_id en /channels".into()))
    }

    /// Consulta el id del usuario al que pertenece el token (`GET /users` sin parámetros, permiso
    /// `user:read`). Es la cuenta que envía con [`KickApi::send_chat`].
    pub async fn current_user_id(&self, token: &str) -> Result<u64, ApiError> {
        let request = self
            .http
            .get(format!("{}/users", self.base_url))
            .bearer_auth(token);
        let response = read_json(request).await?;
        let first = response["data"]
            .as_array()
            .and_then(|items| items.first())
            .ok_or_else(|| ApiError::Unreadable("falta data[0] en /users de Kick".into()))?;
        first["user_id"]
            .as_u64()
            .filter(|id| *id > 0)
            .ok_or_else(|| ApiError::Unreadable("falta user_id en /users".into()))
    }

    /// Consulta el canal al que pertenece el token (`GET /channels` sin parámetros, permiso
    /// `channel:read`). Devuelve `broadcaster_user_id` y `slug` sin depender de que la persona
    /// escriba el nombre del canal a mano.
    pub async fn current_channel(&self, token: &str) -> Result<AuthenticatedChannel, ApiError> {
        let request = self
            .http
            .get(format!("{}/channels", self.base_url))
            .bearer_auth(token);
        let response = read_json(request).await?;
        let first = response["data"]
            .as_array()
            .and_then(|items| items.first())
            .ok_or_else(|| ApiError::Unreadable("falta data[0] en /channels de Kick".into()))?;
        let broadcaster_user_id = first["broadcaster_user_id"]
            .as_u64()
            .filter(|id| *id > 0)
            .ok_or_else(|| ApiError::Unreadable("falta broadcaster_user_id en /channels".into()))?;
        let slug = first["slug"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| ApiError::Unreadable("falta slug en /channels".into()))?
            .to_owned();
        Ok(AuthenticatedChannel {
            broadcaster_user_id,
            slug,
        })
    }

    /// Consulta el usuario (`GET /users`) y el canal (`GET /channels`) del dueño del token.
    pub async fn current_identity(&self, token: &str) -> Result<AuthenticatedIdentity, ApiError> {
        let user_id = self.current_user_id(token).await?;
        let channel = self.current_channel(token).await?;
        Ok(AuthenticatedIdentity {
            user_id,
            broadcaster_user_id: channel.broadcaster_user_id,
            slug: channel.slug,
        })
    }

    /// Pregunta por los usuarios `ids` (`GET /users?id=..&id=..`, permiso `user:read`) y devuelve, de los que tienen
    /// foto de perfil, su id y la dirección de la foto. Una entrada sin `user_id` o sin foto se ignora.
    pub async fn user_avatars(
        &self,
        token: &str,
        ids: &[String],
    ) -> Result<Vec<(String, String)>, ApiError> {
        let query: Vec<(&str, &str)> = ids.iter().map(|id| ("id", id.as_str())).collect();
        let request = self
            .http
            .get(format!("{}/users", self.base_url))
            .bearer_auth(token)
            .query(&query);
        let response = read_json(request).await?;
        let items = response["data"]
            .as_array()
            .ok_or_else(|| ApiError::Unreadable("falta data en /users de Kick".into()))?;
        Ok(items
            .iter()
            .filter_map(|item| {
                let id = match &item["user_id"] {
                    Value::Number(number) => number.to_string(),
                    Value::String(text) if !text.is_empty() => text.clone(),
                    _ => return None,
                };
                let url = item["profile_picture"].as_str().filter(|s| !s.is_empty())?;
                Some((id, url.to_owned()))
            })
            .collect())
    }

    /// Lista las recompensas de puntos del canal al que pertenece el token (`GET /channels/rewards`, permiso
    /// `channel:rewards:read`). Devuelve todas, también las desactivadas. Una entrada sin `id` o sin título se
    /// ignora en lugar de inventarse.
    pub async fn channel_rewards(&self, token: &str) -> Result<Vec<PlatformReward>, ApiError> {
        let request = self
            .http
            .get(format!("{}/channels/rewards", self.base_url))
            .bearer_auth(token);
        let response = read_json(request).await?;
        let items = response["data"].as_array().ok_or_else(|| {
            ApiError::Unreadable("falta data en /channels/rewards de Kick".into())
        })?;
        Ok(items
            .iter()
            .filter_map(|item| {
                // El identificador puede llegar como texto o como número.
                let id = match &item["id"] {
                    Value::String(text) if !text.is_empty() => text.clone(),
                    Value::Number(number) => number.to_string(),
                    _ => return None,
                };
                let title = item["title"].as_str().filter(|s| !s.trim().is_empty())?;
                Some(PlatformReward {
                    id,
                    title: title.to_owned(),
                    cost: item["cost"].as_u64(),
                    enabled: item["is_enabled"].as_bool().unwrap_or(true),
                    description: item["description"].as_str().unwrap_or_default().to_owned(),
                    color: item["background_color"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned(),
                    requires_input: item["is_user_input_required"].as_bool().unwrap_or(false),
                    editable: true,
                })
            })
            .collect())
    }

    /// Crea una recompensa, o cambia la `id` (permiso `channel:rewards:write`).
    pub async fn save_reward(
        &self,
        token: &str,
        id: Option<&str>,
        reward: &NewReward,
    ) -> Result<(), ApiError> {
        let url = format!("{}/channels/rewards", self.base_url);
        let mut body = json!({
            "title": reward.title,
            "cost": reward.cost,
            "description": reward.description,
            "is_user_input_required": reward.requires_input,
        });
        if !reward.color.is_empty() {
            body["background_color"] = json!(reward.color);
        }
        let request = match id {
            Some(id) => self.http.patch(format!("{url}/{id}")),
            None => self.http.post(url),
        };
        read_json(request.bearer_auth(token).json(&body))
            .await
            .map(drop)
    }

    /// Envía un mensaje de chat al canal `broadcaster_user_id` (`POST /chat`).
    pub async fn send_chat(
        &self,
        token: &str,
        broadcaster_user_id: u64,
        content: &str,
    ) -> Result<SentChat, ApiError> {
        let request = self
            .http
            .post(format!("{}/chat", self.base_url))
            .bearer_auth(token)
            .json(&json!({
                "broadcaster_user_id": broadcaster_user_id,
                "content": content,
                "type": "user",
            }));
        let response = read_json(request).await?;
        let data = &response["data"];
        if !data.is_object() {
            return Err(ApiError::Unreadable(
                "falta data en la respuesta de chat de Kick".into(),
            ));
        }
        let is_sent = data["is_sent"].as_bool().unwrap_or(true);
        let message_id = data["message_id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .map(str::to_owned);
        Ok(SentChat {
            message_id,
            is_sent,
        })
    }

    #[cfg(test)]
    pub(crate) fn for_tests(base_url: &str) -> Self {
        Self {
            http: Client::builder().no_proxy().build().unwrap(),
            base_url: base_url.to_owned(),
        }
    }
}

async fn read_json(request: RequestBuilder) -> Result<Value, ApiError> {
    let response = request
        .send()
        .await
        .map_err(|error| ApiError::Network(error.without_url().to_string()))?;
    let status = response.status();
    if status == StatusCode::UNAUTHORIZED {
        return Err(ApiError::Unauthorized);
    }
    if !status.is_success() {
        return Err(rejected(response).await);
    }
    response
        .json()
        .await
        .map_err(|_| ApiError::Unreadable("no es JSON".into()))
}

async fn rejected(response: Response) -> ApiError {
    let status = response.status().as_u16();
    let body = response.text().await.unwrap_or_default();
    ApiError::Rejected {
        status,
        body: body.chars().take(BODY_PREVIEW_CHARS).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::fake_server;

    #[tokio::test]
    async fn current_user_id_lee_el_primer_usuario_y_envia_el_token() {
        let body = r#"{"data":[{"user_id":123,"name":"ana"}],"message":"OK"}"#;
        let server = fake_server(vec![(200, body)]).await;
        let api = KickApi::for_tests(&server.url());

        assert_eq!(api.current_user_id("tok-1").await.unwrap(), 123);

        let request = &server.requests()[0];
        assert!(request.starts_with("GET /users "), "{request}");
        assert!(
            request
                .to_ascii_lowercase()
                .contains("authorization: bearer tok-1"),
            "{request}"
        );
    }

    #[tokio::test]
    async fn current_user_id_rechaza_respuestas_sin_id_valido() {
        for body in [
            r#"{"data":[]}"#,
            r#"{"data":[{"name":"ana"}]}"#,
            r#"{"data":[{"user_id":0}]}"#,
            r#"{"data":[{"user_id":"123"}]}"#,
            "[]",
        ] {
            let server = fake_server(vec![(200, body)]).await;
            let api = KickApi::for_tests(&server.url());
            assert!(
                matches!(api.current_user_id("t").await, Err(ApiError::Unreadable(_))),
                "{body}"
            );
        }
    }

    #[tokio::test]
    async fn current_user_id_distingue_401_y_otros_rechazos() {
        let server = fake_server(vec![(401, "{}"), (403, r#"{"message":"no"}"#)]).await;
        let api = KickApi::for_tests(&server.url());
        assert!(matches!(
            api.current_user_id("t").await,
            Err(ApiError::Unauthorized)
        ));
        assert!(matches!(
            api.current_user_id("t").await,
            Err(ApiError::Rejected { status: 403, .. })
        ));
    }

    #[tokio::test]
    async fn current_identity_lee_usuario_y_canal_del_token() {
        let users = r#"{"data":[{"user_id":123,"name":"ana"}]}"#;
        let channels = r#"{"data":[{"broadcaster_user_id":456,"slug":"ana_live"}]}"#;
        let server = fake_server(vec![(200, users), (200, channels)]).await;
        let api = KickApi::for_tests(&server.url());

        let identity = api.current_identity("tok-1").await.unwrap();
        assert_eq!(
            identity,
            AuthenticatedIdentity {
                user_id: 123,
                broadcaster_user_id: 456,
                slug: "ana_live".to_owned(),
            }
        );
    }

    #[tokio::test]
    async fn current_channel_rechaza_respuestas_sin_slug_o_id() {
        for body in [
            r#"{"data":[]}"#,
            r#"{"data":[{"broadcaster_user_id":0,"slug":"ana"}]}"#,
            r#"{"data":[{"broadcaster_user_id":456,"slug":"   "}]}"#,
            r#"{"data":[{"broadcaster_user_id":456}]}"#,
        ] {
            let server = fake_server(vec![(200, body)]).await;
            let api = KickApi::for_tests(&server.url());
            assert!(
                matches!(api.current_channel("t").await, Err(ApiError::Unreadable(_))),
                "{body}"
            );
        }
    }
}
