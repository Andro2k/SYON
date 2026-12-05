//! Transporte: el `POST` con reqwest, sin seguir redirecciones y con plazos cortos.

use crate::{
    payload::{discord_body, generic_body},
    signature::sign_payload,
};
use reqwest::{
    Client, Error as ReqwestError,
    header::{CONTENT_TYPE, HeaderValue, RETRY_AFTER},
    redirect::Policy,
};
use std::time::Duration;
use syon_app::{
    DeliveryResponse, WebhookEndpoint, WebhookEvent, WebhookFormat, WebhookSendFuture,
    WebhookSender,
};

/// Plazo para abrir la conexión.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
/// Plazo total de una petición, desde que se abre la conexión hasta recibir las cabeceras.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
/// Valor de la cabecera `User-Agent`.
pub const USER_AGENT: &str = "SYON-Webhooks/1";

const EVENT_ID_HEADER: &str = "X-SYON-Event-Id";
const TIMESTAMP_HEADER: &str = "X-SYON-Timestamp";
const SIGNATURE_HEADER: &str = "X-SYON-Signature-256";

/// Entrega webhooks con `reqwest`. Implementa [`WebhookSender`].
#[derive(Debug, Clone)]
pub struct ReqwestWebhookSender {
    client: Client,
}

impl ReqwestWebhookSender {
    /// Cliente con [`CONNECT_TIMEOUT`] y [`REQUEST_TIMEOUT`].
    pub fn new() -> Result<Self, ReqwestError> {
        Self::with_timeouts(CONNECT_TIMEOUT, REQUEST_TIMEOUT)
    }

    /// Cliente con plazos propios, para las pruebas.
    pub fn with_timeouts(connect: Duration, total: Duration) -> Result<Self, ReqwestError> {
        let client = Client::builder()
            .redirect(Policy::none())
            .connect_timeout(connect)
            .timeout(total)
            .user_agent(USER_AGENT)
            .build()?;
        Ok(Self { client })
    }

    async fn deliver(&self, endpoint: &WebhookEndpoint, event: &WebhookEvent) -> DeliveryResponse {
        if let Err(error) = endpoint.validate() {
            return DeliveryResponse::rejected(format!("destino no válido: {error}"));
        }
        let (body, secret) = match endpoint.format {
            WebhookFormat::Generic => (generic_body(event), endpoint.secret.as_ref()),
            WebhookFormat::Discord => (discord_body(event), None),
        };
        let mut request = self
            .client
            .post(endpoint.url.expose())
            .header(CONTENT_TYPE, "application/json")
            .header(EVENT_ID_HEADER, &event.id)
            .header(TIMESTAMP_HEADER, event.timestamp_ms.to_string());
        if let Some(secret) = secret {
            request = request.header(
                SIGNATURE_HEADER,
                sign_payload(secret.expose(), event.timestamp_ms, &body),
            );
        }
        match request.body(body).send().await {
            Ok(response) => {
                let retry_after = response
                    .headers()
                    .get(RETRY_AFTER)
                    .and_then(parse_retry_after);
                DeliveryResponse::received(response.status().as_u16(), retry_after)
            }
            Err(error) if error.is_builder() => DeliveryResponse::rejected("petición mal formada"),
            Err(error) => DeliveryResponse::unreachable(describe(&error)),
        }
    }
}

impl WebhookSender for ReqwestWebhookSender {
    fn send<'a>(
        &'a self,
        endpoint: &'a WebhookEndpoint,
        event: &'a WebhookEvent,
    ) -> WebhookSendFuture<'a> {
        Box::pin(self.deliver(endpoint, event))
    }
}

/// `Retry-After` en segundos. La forma de fecha HTTP no se interpreta: se trata como ausente.
fn parse_retry_after(value: &HeaderValue) -> Option<Duration> {
    value
        .to_str()
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()
        .map(Duration::from_secs)
}

/// Descripción corta de un fallo de red. El texto de `reqwest` incluye la dirección, así que
/// nunca se reproduce.
fn describe(error: &ReqwestError) -> &'static str {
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
mod tests {
    use super::*;
    use crate::{
        signature::hmac_sha256_hex,
        test_support::{FakeServer, Reply},
    };
    use serde_json::Value;
    use std::collections::BTreeSet;
    use syon_app::{WebhookEventType, WebhookPlatform, WebhookSecret, WebhookUrl, WebhookValue};

    const SECRET: &str = "s3cret-de-prueba";
    const TOKEN: &str = "TOKEN-QUE-NO-DEBE-SALIR";

    fn event() -> WebhookEvent {
        WebhookEvent {
            id: "0123456789abcdef0123456789abcdef".to_owned(),
            kind: WebhookEventType::Reward,
            platform: WebhookPlatform::Kick,
            timestamp_ms: 1_764_890_000_000,
            data: vec![
                ("username", WebhookValue::Text("ana".to_owned())),
                ("title", WebhookValue::Text("Hidratarse".to_owned())),
            ],
        }
    }

    fn endpoint(url: &str, secret: Option<&str>) -> WebhookEndpoint {
        WebhookEndpoint {
            id: "e1".to_owned(),
            name: "Casa".to_owned(),
            url: WebhookUrl::parse(url).unwrap(),
            format: WebhookFormat::Generic,
            events: BTreeSet::from([WebhookEventType::Reward]),
            platforms: BTreeSet::from([WebhookPlatform::Kick]),
            secret: secret.map(|s| WebhookSecret::new(s).unwrap()),
            enabled: true,
        }
    }

    fn sender() -> ReqwestWebhookSender {
        ReqwestWebhookSender::new().unwrap()
    }

    async fn send_to(server: &FakeServer, secret: Option<&str>) -> DeliveryResponse {
        let url = format!("{}/hook?token={TOKEN}", server.url());
        sender().send(&endpoint(&url, secret), &event()).await
    }

    #[tokio::test]
    async fn entrega_el_sobre_generico_con_sus_cabeceras_y_su_firma() {
        let server = FakeServer::start(vec![Reply::status(204)]).await;

        let response = send_to(&server, Some(SECRET)).await;

        assert!(response.is_success(), "{response:?}");
        assert_eq!(response.status, 204);
        let requests = server.requests();
        assert_eq!(requests.len(), 1);
        let request = &requests[0];
        assert_eq!(request.method, "POST");
        assert_eq!(request.path, format!("/hook?token={TOKEN}"));
        assert_eq!(request.header("content-type"), Some("application/json"));
        assert_eq!(request.header("user-agent"), Some(USER_AGENT));
        assert_eq!(
            request.header("x-syon-event-id"),
            Some("0123456789abcdef0123456789abcdef")
        );
        assert_eq!(request.header("x-syon-timestamp"), Some("1764890000000"));
        let mut signed = b"1764890000000.".to_vec();
        signed.extend_from_slice(&request.body);
        assert_eq!(
            request.header("x-syon-signature-256"),
            Some(hmac_sha256_hex(SECRET.as_bytes(), &signed).as_str())
        );
        let body: Value = serde_json::from_slice(&request.body).unwrap();
        assert_eq!(body["type"], "reward");
        assert_eq!(body["platform"], "kick");
        assert_eq!(body["data"]["title"], "Hidratarse");
    }

    #[tokio::test]
    async fn sin_secreto_no_hay_firma() {
        let server = FakeServer::start(vec![Reply::status(200)]).await;

        let response = send_to(&server, None).await;

        assert!(response.is_success());
        let requests = server.requests();
        assert_eq!(requests[0].header("x-syon-signature-256"), None);
        assert!(requests[0].header("x-syon-event-id").is_some());
    }

    #[tokio::test]
    async fn un_5xx_se_reintenta() {
        let server = FakeServer::start(vec![Reply::status(503)]).await;

        let response = send_to(&server, None).await;

        assert_eq!(response.status, 503);
        assert!(response.is_retryable());
        assert!(!response.is_success());
    }

    #[tokio::test]
    async fn un_429_trae_su_retry_after() {
        let server =
            FakeServer::start(vec![Reply::status(429).with_header("Retry-After", "7")]).await;

        let response = send_to(&server, None).await;

        assert_eq!(response.status, 429);
        assert_eq!(response.retry_after, Some(Duration::from_secs(7)));
        assert!(response.is_retryable());
    }

    #[tokio::test]
    async fn un_retry_after_en_forma_de_fecha_se_ignora() {
        let server = FakeServer::start(vec![
            Reply::status(429).with_header("Retry-After", "Wed, 21 Oct 2026 07:28:00 GMT"),
        ])
        .await;

        let response = send_to(&server, None).await;

        assert_eq!(response.retry_after, None);
        assert!(response.is_retryable());
    }

    #[tokio::test]
    async fn un_4xx_no_se_reintenta() {
        let server = FakeServer::start(vec![Reply::status(404)]).await;

        let response = send_to(&server, None).await;

        assert_eq!(response.status, 404);
        assert!(!response.is_retryable());
        assert!(!response.is_success());
    }

    #[tokio::test]
    async fn no_sigue_redirecciones() {
        let server =
            FakeServer::start(vec![Reply::status(302).with_header("Location", "/otra")]).await;

        let response = send_to(&server, None).await;

        assert_eq!(response.status, 302);
        assert!(!response.is_success());
        assert!(!response.is_retryable());
        assert_eq!(server.requests().len(), 1);
    }

    #[tokio::test]
    async fn sin_servidor_es_reintentable_y_no_cita_la_direccion() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);
        let url = format!("http://{addr}/hook?token={TOKEN}");

        let response = sender().send(&endpoint(&url, Some(SECRET)), &event()).await;

        assert_eq!(response.status, 0);
        assert!(response.is_retryable());
        let detail = response.detail.unwrap();
        assert!(!detail.contains(TOKEN), "{detail}");
        assert!(!detail.contains(SECRET), "{detail}");
        assert!(!detail.contains(&addr.to_string()), "{detail}");
        assert!(!detail.contains("127.0.0.1"), "{detail}");
    }

    #[tokio::test]
    async fn un_destino_que_no_responde_agota_el_plazo() {
        let server = FakeServer::start(vec![Reply::hang()]).await;
        let sender = ReqwestWebhookSender::with_timeouts(
            Duration::from_millis(200),
            Duration::from_millis(300),
        )
        .unwrap();
        let url = format!("{}/hook?token={TOKEN}", server.url());

        let response = sender.send(&endpoint(&url, None), &event()).await;

        assert_eq!(response.status, 0);
        assert!(response.is_retryable());
        assert_eq!(response.detail.as_deref(), Some("plazo agotado"));
    }

    #[tokio::test]
    async fn un_destino_invalido_se_rechaza_sin_tocar_la_red() {
        let server = FakeServer::start(vec![Reply::status(200)]).await;
        let url = format!("{}/api/webhooks/1/{TOKEN}", server.url());
        let mut discord = endpoint(&url, None);
        discord.format = WebhookFormat::Discord;

        let response = sender().send(&discord, &event()).await;

        assert_eq!(response.status, 0);
        assert!(!response.is_retryable());
        assert!(!response.is_success());
        let detail = response.detail.unwrap();
        assert!(detail.contains("https"), "{detail}");
        assert!(!detail.contains(TOKEN), "{detail}");
        assert!(server.requests().is_empty());
    }

    #[tokio::test]
    async fn el_destino_sin_eventos_tambien_se_rechaza() {
        let server = FakeServer::start(vec![Reply::status(200)]).await;
        let mut empty = endpoint(&format!("{}/hook", server.url()), None);
        empty.events.clear();

        let response = sender().send(&empty, &event()).await;

        assert!(!response.is_retryable());
        assert!(server.requests().is_empty());
    }

    #[tokio::test]
    async fn envia_aunque_el_destino_este_desactivado() {
        let server = FakeServer::start(vec![Reply::status(200)]).await;
        let mut off = endpoint(&format!("{}/hook", server.url()), None);
        off.enabled = false;

        let response = sender().send(&off, &event()).await;

        assert!(response.is_success());
    }

    #[test]
    fn el_retry_after_solo_admite_segundos_enteros() {
        let parse = |text: &str| parse_retry_after(&HeaderValue::from_str(text).unwrap());
        assert_eq!(parse("3"), Some(Duration::from_secs(3)));
        assert_eq!(parse(" 12 "), Some(Duration::from_secs(12)));
        assert_eq!(parse("0"), Some(Duration::ZERO));
        assert_eq!(parse("-1"), None);
        assert_eq!(parse("1.5"), None);
        assert_eq!(parse(""), None);
    }
}
