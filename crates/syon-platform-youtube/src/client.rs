use crate::{
    ChatError, ChatMessage,
    parse::{self, Source},
};
use reqwest::{Client, RequestBuilder, header, redirect};
use serde_json::{Value, json};
use std::time::Duration;

const BASE: &str = "https://www.youtube.com";
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
                          (KHTML, like Gecko) Chrome/140.0 Safari/537.36";
const MAX_BODY: usize = 8 * 1024 * 1024;

/// Lector del chat de un directo.
pub struct LiveChat {
    http: Client,
    version: String,
    continuation: String,
    wait: Duration,
}

impl LiveChat {
    /// Abre el chat de un directo a partir de su enlace o identificador, o del `@usuario` del canal.
    pub async fn connect(video: &str) -> Result<Self, ChatError> {
        let source = Source::parse(video).ok_or(ChatError::InvalidVideo)?;
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        // Las redirecciones solo pueden quedarse en youtube.com.
        let policy = redirect::Policy::custom(|attempt| {
            let ours = attempt.url().host_str() == Some("www.youtube.com");
            if ours && attempt.previous().len() < 5 {
                attempt.follow()
            } else {
                attempt.stop()
            }
        });
        let http = Client::builder()
            .user_agent(USER_AGENT)
            .redirect(policy)
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(network)?;
        let id = match source {
            Source::Video(id) => id,
            Source::Handle(handle) => {
                let page = http.get(format!("{BASE}/@{handle}/live"));
                parse::live_video(&String::from_utf8_lossy(&read(page).await?))
                    .ok_or(ChatError::NoChat)?
            }
        };
        let page = http.get(format!("{BASE}/live_chat?is_popout=1&v={id}"));
        let (version, continuation) =
            parse::chat_page(&String::from_utf8_lossy(&read(page).await?))?;
        Ok(Self {
            http,
            version,
            continuation,
            wait: Duration::ZERO,
        })
    }

    /// Espera lo que pidió YouTube y devuelve los mensajes nuevos (puede ser una lista vacía).
    ///
    /// La primera llamada incluye el historial reciente del chat.
    pub async fn next_messages(&mut self) -> Result<Vec<ChatMessage>, ChatError> {
        tokio::time::sleep(self.wait).await;
        let body = json!({
            "context": {"client": {"clientName": "WEB", "clientVersion": self.version}},
            "continuation": self.continuation,
        });
        let request = self
            .http
            .post(format!(
                "{BASE}/youtubei/v1/live_chat/get_live_chat?prettyPrint=false"
            ))
            .json(&body);
        let response: Value = serde_json::from_slice(&read(request).await?)
            .map_err(|_| ChatError::Unexpected("no es JSON"))?;
        let batch = parse::batch(&response)?;
        self.continuation = batch.continuation;
        self.wait = batch.wait;
        Ok(batch.messages)
    }
}

async fn read(request: RequestBuilder) -> Result<Vec<u8>, ChatError> {
    // La cookie evita la pantalla de consentimiento que YouTube muestra en algunos países.
    let mut response = request
        .header(header::COOKIE, "SOCS=CAI")
        .send()
        .await
        .map_err(network)?;
    if !response.status().is_success() {
        return Err(ChatError::Status(response.status().as_u16()));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(network)? {
        if body.len() + chunk.len() > MAX_BODY {
            return Err(ChatError::TooLarge);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

fn network(error: reqwest::Error) -> ChatError {
    // Sin la URL: lleva el identificador del vídeo y la continuación.
    ChatError::Network(error.without_url().to_string())
}
