//! Funciones puras sobre lo que devuelve YouTube. Todo campo ausente se tolera (ADR-0013).

use crate::ChatError;
use serde_json::Value;
use std::time::Duration;

/// Un mensaje del chat.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChatMessage {
    /// Identificador del mensaje.
    pub id: String,
    /// Nombre visible del autor.
    pub author: String,
    /// Identificador del canal del autor.
    pub author_channel_id: String,
    /// Dirección de la foto de perfil del autor; vacía si no llegó.
    pub author_photo: String,
    /// Texto; los emojis propios del canal salen como `:atajo:`.
    pub text: String,
    /// El autor es el dueño del canal.
    pub is_owner: bool,
    /// El autor es moderador.
    pub is_moderator: bool,
    /// El autor es miembro del canal.
    pub is_member: bool,
    /// Importe de un Super Chat o Super Sticker, tal como lo muestra YouTube.
    pub amount: Option<String>,
}

/// Lo que sale de una consulta al chat.
#[derive(Debug)]
pub(crate) struct Batch {
    pub messages: Vec<ChatMessage>,
    pub continuation: String,
    pub wait: Duration,
}

/// Extrae el identificador de un enlace (`watch?v=`, `youtu.be/`, `/live/`) o lo devuelve si ya lo es.
pub fn video_id(input: &str) -> Option<String> {
    // La terminal puede dejar barras de escape al pegar (`watch\?v\=`); un enlace no las lleva.
    let input = input.trim().replace('\\', "");
    let input = input.as_str();
    let id = ["?v=", "&v=", "youtu.be/", "/live/"]
        .iter()
        .find_map(|mark| input.split_once(mark).map(|(_, rest)| rest))
        .unwrap_or(input);
    let id = id.split(['&', '?', '#', '/']).next().unwrap_or_default();
    let valid = id.len() == 11
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    valid.then(|| id.to_owned())
}

/// De dónde sacar el chat: un directo concreto o el que esté emitiendo un canal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Source {
    Video(String),
    Handle(String),
}

impl Source {
    /// Acepta un enlace o identificador de directo, `@usuario` o el enlace de un canal con `@usuario`.
    pub(crate) fn parse(input: &str) -> Option<Self> {
        let input = input.trim();
        let handle = input
            .strip_prefix('@')
            .or_else(|| input.split_once("youtube.com/@").map(|(_, rest)| rest));
        let Some(handle) = handle else {
            return video_id(input).map(Self::Video);
        };
        let handle = handle.split(['/', '?', '#']).next().unwrap_or_default();
        let valid = !handle.is_empty()
            && handle
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_'));
        valid.then(|| Self::Handle(handle.to_owned()))
    }
}

/// El directo al que apunta la página `/@usuario/live`; `None` si el canal no está emitiendo.
pub(crate) fn live_video(html: &str) -> Option<String> {
    let (_, rest) = html.split_once("<link rel=\"canonical\" href=\"")?;
    let (url, _) = rest.split_once('"')?;
    url.contains("/watch?v=").then(|| video_id(url)).flatten()
}

/// Versión del cliente web y primera continuación, leídas de la página `live_chat`.
pub(crate) fn chat_page(html: &str) -> Result<(String, String), ChatError> {
    let version = html
        .split_once("\"INNERTUBE_CLIENT_VERSION\":\"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(version, _)| version.to_owned())
        .ok_or(ChatError::Unexpected("falta la versión del cliente"))?;
    let data = initial_data(html).ok_or(ChatError::NoChat)?;
    let chat = &data["contents"]["liveChatRenderer"];
    // La segunda vista es «Chat en directo»; la primera filtra mensajes («Chat destacado»).
    let all = chat["header"]["liveChatHeaderRenderer"]["viewSelector"]["sortFilterSubMenuRenderer"]
        ["subMenuItems"][1]["continuation"]["reloadContinuationData"]["continuation"]
        .as_str();
    let continuation = all
        .map(str::to_owned)
        .or_else(|| next_continuation(chat).map(|(token, _)| token))
        .ok_or(ChatError::NoChat)?;
    Ok((version, continuation))
}

/// El objeto `ytInitialData` incrustado en la página.
fn initial_data(html: &str) -> Option<Value> {
    let (_, rest) = html.split_once("ytInitialData")?;
    let rest = &rest[rest.find('{')?..];
    serde_json::Deserializer::from_str(rest)
        .into_iter::<Value>()
        .next()?
        .ok()
}

fn next_continuation(chat: &Value) -> Option<(String, Duration)> {
    let entry = chat["continuations"][0].as_object()?;
    let data = entry.values().next()?;
    let token = data["continuation"].as_str()?.to_owned();
    // YouTube propone esperas largas porque su web además recibe avisos de mensajes nuevos, que aquí no
    // hay: se acota a 1,5 s para que el chat no llegue tarde.
    let millis = data["timeoutMs"].as_u64().unwrap_or(1500).clamp(1000, 1500);
    Some((token, Duration::from_millis(millis)))
}

/// Mensajes nuevos y siguiente continuación de una respuesta de `get_live_chat`.
pub(crate) fn batch(response: &Value) -> Result<Batch, ChatError> {
    let chat = &response["continuationContents"]["liveChatContinuation"];
    let (continuation, wait) = next_continuation(chat).ok_or(ChatError::Ended)?;
    let messages = chat["actions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|action| message(&action["addChatItemAction"]["item"]))
        .collect();
    Ok(Batch {
        messages,
        continuation,
        wait,
    })
}

fn message(item: &Value) -> Option<ChatMessage> {
    let renderer = [
        "liveChatTextMessageRenderer",
        "liveChatPaidMessageRenderer",
        "liveChatPaidStickerRenderer",
        "liveChatMembershipItemRenderer",
    ]
    .iter()
    .find_map(|kind| item.get(kind))?;
    let body = if renderer["message"].is_null() {
        &renderer["headerSubtext"]
    } else {
        &renderer["message"]
    };
    let mut message = ChatMessage {
        id: string(&renderer["id"]),
        author: string(&renderer["authorName"]["simpleText"]),
        author_channel_id: string(&renderer["authorExternalChannelId"]),
        text: text(body),
        // Las miniaturas vienen de menor a mayor.
        author_photo: renderer["authorPhoto"]["thumbnails"]
            .as_array()
            .and_then(|sizes| sizes.last())
            .map(|size| string(&size["url"]))
            .unwrap_or_default(),
        amount: renderer["purchaseAmountText"]["simpleText"]
            .as_str()
            .map(str::to_owned),
        ..ChatMessage::default()
    };
    for badge in renderer["authorBadges"].as_array().into_iter().flatten() {
        let badge = &badge["liveChatAuthorBadgeRenderer"];
        match badge["icon"]["iconType"].as_str() {
            Some("OWNER") => message.is_owner = true,
            Some("MODERATOR") => message.is_moderator = true,
            // Las insignias de miembro llevan una imagen propia en lugar de un icono.
            _ => message.is_member |= !badge["customThumbnail"].is_null(),
        }
    }
    Some(message)
}

fn string(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn text(message: &Value) -> String {
    let mut out = String::new();
    for run in message["runs"].as_array().into_iter().flatten() {
        if let Some(part) = run["text"].as_str() {
            out.push_str(part);
            continue;
        }
        let emoji = &run["emoji"];
        // Un emoji normal trae el carácter en `emojiId`; uno del canal, un atajo.
        let shortcut = emoji["shortcuts"][0].as_str();
        let part = match shortcut {
            Some(shortcut) if emoji["isCustomEmoji"].as_bool() == Some(true) => shortcut,
            _ => emoji["emojiId"].as_str().unwrap_or_default(),
        };
        out.push_str(part);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reconoce_las_formas_de_enlace() {
        for input in [
            "dQw4w9WgXcQ",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=1",
            "https://youtu.be/dQw4w9WgXcQ?si=x",
            r"https://www.youtube.com/watch\?v\=dQw4w9WgXcQ",
            "https://www.youtube.com/live/dQw4w9WgXcQ",
        ] {
            assert_eq!(video_id(input).as_deref(), Some("dQw4w9WgXcQ"), "{input}");
        }
        assert_eq!(video_id("https://example.com/"), None);
    }

    #[test]
    fn distingue_un_canal_de_un_video() {
        let channel = Some(Source::Handle("TheAndro2K".to_owned()));
        assert_eq!(Source::parse("@TheAndro2K"), channel);
        assert_eq!(
            Source::parse("https://www.youtube.com/@TheAndro2K/live"),
            channel
        );
        assert_eq!(
            Source::parse("https://www.youtube.com/live/JD-kMIpDfnY"),
            Some(Source::Video("JD-kMIpDfnY".to_owned()))
        );
        assert_eq!(Source::parse("@"), None);
    }

    #[test]
    fn solo_un_canal_en_directo_apunta_a_un_video() {
        let live = r#"<link rel="canonical" href="https://www.youtube.com/watch?v=JD-kMIpDfnY">"#;
        assert_eq!(live_video(live).as_deref(), Some("JD-kMIpDfnY"));
        let off = r#"<link rel="canonical" href="https://www.youtube.com/channel/UCabc">"#;
        assert_eq!(live_video(off), None);
    }

    #[test]
    fn lee_la_vista_completa_de_la_pagina() {
        let data = json!({"contents": {"liveChatRenderer": {"header": {"liveChatHeaderRenderer": {
        "viewSelector": {"sortFilterSubMenuRenderer": {"subMenuItems": [
            {"continuation": {"reloadContinuationData": {"continuation": "destacado"}}},
            {"continuation": {"reloadContinuationData": {"continuation": "todo"}}},
        ]}}}}}}});
        let html = format!(
            "<script>\"INNERTUBE_CLIENT_VERSION\":\"2.1\"</script><script>var ytInitialData = {data};</script>"
        );
        let (version, continuation) = chat_page(&html).unwrap();
        assert_eq!((version.as_str(), continuation.as_str()), ("2.1", "todo"));
    }

    #[test]
    fn traduce_mensajes_e_ignora_lo_desconocido() {
        let response = json!({"continuationContents": {"liveChatContinuation": {
            "continuations": [{"timedContinuationData": {"continuation": "c2", "timeoutMs": 10}}],
            "actions": [
                {"addChatItemAction": {"item": {"liveChatPaidMessageRenderer": {
                    "id": "1",
                    "authorName": {"simpleText": "Ana"},
                    "authorPhoto": {"thumbnails": [
                        {"url": "https://yt4.ggpht.com/a=s32"},
                        {"url": "https://yt4.ggpht.com/a=s64"},
                    ]},
                    "purchaseAmountText": {"simpleText": "$5.00"},
                    "authorBadges": [{"liveChatAuthorBadgeRenderer": {"icon": {"iconType": "MODERATOR"}}}],
                    "message": {"runs": [
                        {"text": "hola "},
                        {"emoji": {"emojiId": "UC/x", "isCustomEmoji": true, "shortcuts": [":syon:"]}},
                    ]},
                }}}},
                {"markChatItemAsDeletedAction": {}},
            ],
        }}});
        let batch = batch(&response).unwrap();
        assert_eq!(batch.continuation, "c2");
        assert_eq!(batch.wait, Duration::from_secs(1));
        assert_eq!(batch.messages.len(), 1);
        let message = &batch.messages[0];
        assert_eq!(message.text, "hola :syon:");
        assert_eq!(message.author_photo, "https://yt4.ggpht.com/a=s64");
        assert_eq!(message.amount.as_deref(), Some("$5.00"));
        assert!(message.is_moderator && !message.is_member);
    }

    #[test]
    fn sin_continuacion_el_chat_termino() {
        assert!(matches!(batch(&json!({})), Err(ChatError::Ended)));
    }
}
