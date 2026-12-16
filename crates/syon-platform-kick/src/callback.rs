use crate::{error::OAuthError, frames::KickChannelIds};
use reqwest::Url;
use serde_json::{Value, json};
use std::{collections::HashMap, time::Duration};
use syon_app::{AuthPage, auth_page};
use syon_domain::Platform;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time,
};

/// Qué significa una petición recibida en la dirección de callback.
#[derive(Debug, PartialEq)]
pub(crate) enum Callback {
    /// Autorización concedida, con su `code`.
    Code(String),
    /// Kick rechazó la autorización o la respuesta no es válida.
    Failed(String),
    /// No es la petición esperada (por ejemplo, el `favicon.ico`).
    Unrelated,
}

/// Interpreta la primera línea de una petición HTTP. Solo cuenta un `GET` a `expected_path` con el
/// `state` esperado, que protege contra CSRF.
pub(crate) fn parse_callback(request: &str, expected_path: &str, expected_state: &str) -> Callback {
    let target = request.lines().next().and_then(|line| {
        let mut parts = line.split_whitespace();
        (parts.next() == Some("GET"))
            .then(|| parts.next())
            .flatten()
    });
    let Some(url) = target.and_then(|t| Url::parse("http://localhost").ok()?.join(t).ok()) else {
        return Callback::Unrelated;
    };
    if url.path() != expected_path {
        return Callback::Unrelated;
    }
    let params: HashMap<String, String> = url.query_pairs().into_owned().collect();
    if let Some(error) = params.get("error") {
        let detail = params.get("error_description").map_or("", String::as_str);
        return Callback::Failed(format!("Kick rechazó la autorización: {error} {detail}"));
    }
    if params.get("state").map(String::as_str) != Some(expected_state) {
        return Callback::Failed("el parámetro state no coincide (posible CSRF)".into());
    }
    match params.get("code") {
        Some(code) => Callback::Code(code.clone()),
        None => Callback::Failed("la respuesta de Kick no incluye el code".into()),
    }
}

/// Script que la página de autorización ejecuta para leer el canal desde el navegador.
const CHANNEL_SYNC_SCRIPT: &str = r#"<script>
(async () => {
  const el = (id) => document.getElementById(id);
  const show = (title, detail, status, note) => {
    el('t').textContent = title;
    el('d').textContent = detail;
    el('st').textContent = status;
    el('n').textContent = note;
  };
  const done = () => show('Autorización completada', 'Ya puedes volver a SYON.', 'Autorizada', 'Puedes cerrar esta pestaña');
  const sendIds = async (payload) => {
    await fetch('/auth/channel-ids', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload)
    }).catch(() => {});
  };
  let slug = null;
  for (let i = 0; i < 40; i++) {
    try {
      const r = await fetch('/auth/channel-target');
      if (r.ok) {
        const d = await r.json();
        if (d && d.slug) { slug = d.slug; break; }
      }
    } catch (_) {}
    await new Promise(r => setTimeout(r, 150));
  }
  if (!slug) {
    done();
    return;
  }
  const url = 'https://kick.com/api/v2/channels/' + encodeURIComponent(slug);
  try {
    const res = await fetch(url);
    if (!res.ok) throw new Error('HTTP ' + res.status);
    const data = await res.json();
    const channelId = Number(data && data.id);
    const chatroomId = Number(data && data.chatroom && data.chatroom.id);
    if (channelId > 0 && chatroomId > 0) {
      await sendIds({ channel_id: channelId, chatroom_id: chatroomId });
      done();
      setTimeout(() => window.close(), 600);
      return;
    }
    throw new Error('JSON incompleto');
  } catch (_) {
    document.getElementById('api-link').href = url;
    document.getElementById('manual').hidden = false;
    show('Falta un paso', 'Copia el texto del enlace y pégalo aquí.', 'Pendiente', '');
    document.getElementById('save').onclick = async () => {
      try {
        const parsed = JSON.parse(document.getElementById('raw').value);
        const channelId = Number(parsed && parsed.id);
        const chatroomId = Number(parsed && parsed.chatroom && parsed.chatroom.id);
        if (!(channelId > 0 && chatroomId > 0)) {
          el('d').textContent = 'El JSON no contiene id y chatroom.id válidos.';
          return;
        }
        await sendIds({ channel_id: channelId, chatroom_id: chatroomId });
        document.getElementById('manual').hidden = true;
        done();
        setTimeout(() => window.close(), 600);
      } catch (e) {
        el('d').textContent = 'JSON inválido: ' + e.message;
      }
    };
    document.getElementById('skip').onclick = async () => {
      await sendIds({});
      document.getElementById('manual').hidden = true;
      done();
    };
  }
})();
</script>"#;

/// Atiende conexiones en `listener` hasta recibir el `code`. Responde la página de autorización al
/// navegador y sigue esperando ante peticiones ajenas.
pub(crate) async fn wait_for_code(
    listener: &TcpListener,
    path: &str,
    state: &str,
) -> Result<String, OAuthError> {
    wait_for_code_inner(listener, path, state, false).await
}

/// Igual que [`wait_for_code`], pero deja en el navegador un script que consulta `v2/channels/<slug>`
/// y devuelve `channel_id` y `chatroom_id` al servidor local.
pub(crate) async fn wait_for_code_with_channel_sync(
    listener: &TcpListener,
    path: &str,
    state: &str,
) -> Result<String, OAuthError> {
    wait_for_code_inner(listener, path, state, true).await
}

async fn wait_for_code_inner(
    listener: &TcpListener,
    path: &str,
    state: &str,
    sync_channel: bool,
) -> Result<String, OAuthError> {
    loop {
        let (mut stream, _) = listener.accept().await.map_err(OAuthError::Callback)?;
        let request = read_http_request(&mut stream).await;
        let (status, body, outcome) = match parse_callback(&request, path, state) {
            Callback::Code(code) => {
                let html = if sync_channel {
                    auth_page(
                        Platform::Kick,
                        AuthPage::SyncingChannel,
                        CHANNEL_SYNC_SCRIPT,
                    )
                } else {
                    auth_page(Platform::Kick, AuthPage::Received, "")
                };
                ("200 OK", html, Some(Ok(code)))
            }
            Callback::Failed(reason) => (
                "400 Bad Request",
                auth_page(Platform::Kick, AuthPage::Rejected, ""),
                Some(Err(reason)),
            ),
            Callback::Unrelated => ("404 Not Found", "No encontrado.".to_owned(), None),
        };
        write_http_reply(&mut stream, status, "text/html; charset=utf-8", &body).await;
        match outcome {
            Some(Ok(code)) => return Ok(code),
            Some(Err(reason)) => return Err(OAuthError::Authorization(reason)),
            None => continue,
        }
    }
}

/// Espera brevemente a que la pestaña de callback del navegador consulte `slug` y envíe
/// `channel_id` y `chatroom_id`. Si el usuario cierra la pestaña o vence el plazo, devuelve `None`.
pub(crate) async fn wait_for_channel_ids(
    listener: &TcpListener,
    slug: &str,
) -> Option<KickChannelIds> {
    time::timeout(Duration::from_secs(45), serve_channel_sync(listener, slug))
        .await
        .ok()
        .flatten()
}

async fn serve_channel_sync(listener: &TcpListener, slug: &str) -> Option<KickChannelIds> {
    loop {
        let (mut stream, _) = listener.accept().await.ok()?;
        let request = read_http_request(&mut stream).await;
        let first_line = request.lines().next().unwrap_or_default();
        let mut parts = first_line.split_whitespace();
        let method = parts.next().unwrap_or_default();
        let target = parts.next().unwrap_or_default();
        match (method, target) {
            ("GET", "/auth/channel-target") => {
                let payload = json!({ "slug": slug }).to_string();
                write_http_reply(&mut stream, "200 OK", "application/json", &payload).await;
            }
            ("POST", "/auth/channel-ids") => {
                let raw_body = request.split_once("\r\n\r\n").map_or("", |(_, b)| b);
                let parsed = serde_json::from_str::<Value>(raw_body).unwrap_or(Value::Null);
                let channel_id = parsed["channel_id"].as_u64().filter(|&id| id > 0);
                let chatroom_id = parsed["chatroom_id"].as_u64().filter(|&id| id > 0);
                write_http_reply(&mut stream, "200 OK", "application/json", r#"{"ok":true}"#).await;
                return channel_id
                    .zip(chatroom_id)
                    .map(|(channel_id, chatroom_id)| KickChannelIds {
                        channel_id,
                        chatroom_id,
                    });
            }
            _ => {
                write_http_reply(&mut stream, "404 Not Found", "text/plain", "not found").await;
            }
        }
    }
}

async fn read_http_request(stream: &mut TcpStream) -> String {
    let mut data = Vec::new();
    let mut chunk = [0u8; 2048];
    while let Ok(read) = stream.read(&mut chunk).await {
        if read == 0 {
            break;
        }
        data.extend_from_slice(&chunk[..read]);
        let text = String::from_utf8_lossy(&data);
        if let Some(end) = text.find("\r\n\r\n") {
            let content_length = text[..end]
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                })
                .unwrap_or(0);
            if data.len() >= end + 4 + content_length {
                break;
            }
        }
    }
    String::from_utf8_lossy(&data).into_owned()
}

async fn write_http_reply(stream: &mut TcpStream, status: &str, content_type: &str, body: &str) {
    let reply = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(reply.as_bytes()).await.ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    const OK: &str = "GET /auth/callback?code=abc&state=xyz HTTP/1.1\r\nHost: localhost\r\n\r\n";

    #[test]
    fn acepta_el_code_con_el_state_correcto() {
        assert_eq!(
            parse_callback(OK, "/auth/callback", "xyz"),
            Callback::Code("abc".into())
        );
    }

    #[test]
    fn rechaza_un_state_distinto() {
        assert!(matches!(
            parse_callback(OK, "/auth/callback", "otro"),
            Callback::Failed(m) if m.contains("CSRF")
        ));
    }

    #[test]
    fn ignora_otras_rutas_y_otros_metodos() {
        assert_eq!(
            parse_callback("GET /favicon.ico HTTP/1.1\r\n\r\n", "/auth/callback", "xyz"),
            Callback::Unrelated
        );
        assert_eq!(
            parse_callback(
                "POST /auth/callback HTTP/1.1\r\n\r\n",
                "/auth/callback",
                "xyz"
            ),
            Callback::Unrelated
        );
        assert_eq!(
            parse_callback("", "/auth/callback", "xyz"),
            Callback::Unrelated
        );
    }

    #[test]
    fn informa_del_rechazo_de_kick_y_de_la_falta_de_code() {
        let denegado = "GET /auth/callback?error=access_denied&state=xyz HTTP/1.1\r\n\r\n";
        assert!(matches!(
            parse_callback(denegado, "/auth/callback", "xyz"),
            Callback::Failed(m) if m.contains("access_denied")
        ));
        let sin_code = "GET /auth/callback?state=xyz HTTP/1.1\r\n\r\n";
        assert!(matches!(
            parse_callback(sin_code, "/auth/callback", "xyz"),
            Callback::Failed(m) if m.contains("code")
        ));
    }
}
