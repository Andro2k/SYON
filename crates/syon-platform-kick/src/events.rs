use serde_json::Value;
use std::sync::atomic::{AtomicU64, Ordering};
use syon_domain::{
    ChatEmote, ChatMessage, ChatRoles, EventKind, MessageId, PinnedMessage, PollOption,
    PollSnapshot, Timestamp, User,
};

/// Contador de los ids fabricados para mensajes que el feed manda sin id. Sin él, dos mensajes del
/// mismo autor en el mismo milisegundo tendrían el mismo id y el engine descartaría el segundo como
/// duplicado.
static FABRICATED_IDS: AtomicU64 = AtomicU64::new(0);

/// Eventos del feed de Kick que existen pero SYON aún no modela: el borrado completo del chat. Se omite
/// en lugar de llegar como [`EventKind::Unknown`], que la consola muestra como «evento desconocido».
/// Las encuestas y los mensajes fijados ya se traducen (P24); un evento realmente nuevo sigue
/// llegando como `Unknown`.
const NOT_MODELED_EVENTS: [&str; 1] = ["ChatroomClearEvent"];

/// Interpreta una publicación del feed (`push.pub`) y la traduce a un [`EventKind`].
///
/// Devuelve `None` si la publicación no trae el nombre de un evento o si es uno de los que SYON
/// omite a propósito (véase `NOT_MODELED_EVENTS`). Un evento que no se conoce o
/// al que le faltan campos obligatorios llega como [`EventKind::Unknown`]. `received_at` solo se
/// usa para fabricar el id de un mensaje de chat que no lo trae.
pub fn event_from_publication(publication: &Value, received_at: Timestamp) -> Option<EventKind> {
    event_from_publication_with_user_id(publication, received_at, None)
}

/// Traduce una publicación y marca como propios los chats cuyo autor tiene el id `self_user_id`, el de
/// la cuenta que autorizó la sesión, cuando se conoce.
pub(crate) fn event_from_publication_with_user_id(
    publication: &Value,
    received_at: Timestamp,
    self_user_id: Option<u64>,
) -> Option<EventKind> {
    let name = publication["data"]["event"].as_str()?;
    if NOT_MODELED_EVENTS.contains(&short_name(name)) {
        log::debug!(
            "kick: evento omitido porque SYON no lo modela: {}",
            short_name(name)
        );
        return None;
    }
    let data = decode_payload(&publication["data"]["data"]);
    Some(translate_with_user_id(
        name,
        &data,
        received_at,
        self_user_id,
    ))
}

/// Traduce un evento por su nombre (con o sin espacio de nombres) y sus datos ya decodificados.
#[cfg(test)]
fn translate(name: &str, data: &Value, received_at: Timestamp) -> EventKind {
    translate_with_user_id(name, data, received_at, None)
}

fn translate_with_user_id(
    name: &str,
    data: &Value,
    received_at: Timestamp,
    self_user_id: Option<u64>,
) -> EventKind {
    let known = match short_name(name) {
        "ChatMessageEvent" => chat(data, received_at, self_user_id),
        "MessageDeletedEvent" => message_deleted(data),
        "UserBannedEvent" => user_banned(data),
        "SubscriptionEvent" => subscription(data),
        "GiftedSubscriptionsEvent" => gifted_subs(data),
        "RewardRedeemedEvent" => reward(data),
        "FollowersUpdated" => followers(data),
        "GoalProgressUpdateEvent" => goal_followers(data),
        "StreamerIsLive" => Some(EventKind::StreamStarted {
            title: text(data, &["livestream", "session_title"]),
        }),
        "StopStreamBroadcast" => Some(EventKind::StreamEnded),
        "PollUpdateEvent" => poll_updated(data),
        "PollDeleteEvent" => Some(EventKind::PollDeleted),
        "PinnedMessageCreatedEvent" => pinned_created(data),
        "PinnedMessageDeletedEvent" => Some(EventKind::PinnedMessageCleared),
        _ => None,
    };
    known.unwrap_or_else(|| {
        log::debug!(
            "kick: evento sin traducir {}: {}",
            short_name(name),
            shape(data)
        );
        EventKind::Unknown {
            name: short_name(name).to_owned(),
        }
    })
}

/// Profundidad máxima y tamaño máximo (en caracteres) de [`shape`].
const SHAPE_MAX_DEPTH: usize = 5;
const SHAPE_MAX_CHARS: usize = 800;

/// Forma de un dato para el registro, sin contenido de texto: conserva los nombres de los campos y
/// los números, booleanos y nulos, y sustituye cada texto por su longitud. Sirve para ver cómo es un
/// evento que no se traduce sin dejar en el registro nombres de usuario ni mensajes.
fn shape(value: &Value) -> String {
    let mut text = shape_value(value, 0).to_string();
    if text.chars().count() > SHAPE_MAX_CHARS {
        text = text.chars().take(SHAPE_MAX_CHARS).collect::<String>() + "…";
    }
    text
}

fn shape_value(value: &Value, depth: usize) -> Value {
    if depth >= SHAPE_MAX_DEPTH && matches!(value, Value::Object(_) | Value::Array(_)) {
        return Value::String("…".to_owned());
    }
    match value {
        Value::String(text) => {
            Value::String(format!("<texto de {} caracteres>", text.chars().count()))
        }
        Value::Array(items) => {
            let mut shown: Vec<Value> = items
                .iter()
                .take(2)
                .map(|item| shape_value(item, depth + 1))
                .collect();
            if items.len() > 2 {
                shown.push(Value::String(format!("…y {} más", items.len() - 2)));
            }
            Value::Array(shown)
        }
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(key, field)| (key.clone(), shape_value(field, depth + 1)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// `App\Events\ChatMessageEvent` -> `ChatMessageEvent`.
fn short_name(name: &str) -> &str {
    name.rsplit('\\').next().unwrap_or(name)
}

/// El dato interno puede ser un objeto JSON o una cadena que contiene JSON.
fn decode_payload(raw: &Value) -> Value {
    match raw {
        Value::String(serialized) => serde_json::from_str(serialized).unwrap_or(Value::Null),
        other => other.clone(),
    }
}

/// Lee un texto o un número no vacío en la ruta indicada.
fn text(value: &Value, path: &[&str]) -> Option<String> {
    let found = path
        .iter()
        .try_fold(value, |current, key| current.get(*key))?;
    match found {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Convierte a `u32` saturando en lugar de fallar.
fn saturating_u32(value: u64) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn chat(d: &Value, received_at: Timestamp, self_user_id: Option<u64>) -> Option<EventKind> {
    let author = text(d, &["sender", "username"])?;
    // Se conserva el id recibido; el valor fabricado permite mostrar feeds que no lo traen.
    let id = text(d, &["id"])
        .or_else(|| text(d, &["message_id"]))
        .unwrap_or_else(|| {
            let sequence = FABRICATED_IDS.fetch_add(1, Ordering::Relaxed);
            format!("{author}@{}#{sequence}", received_at.as_unix_ms())
        });
    // La API pública documenta `sender.user_id`; se sospecha que el feed en tiempo real manda `sender.id`.
    let author_id = text(d, &["sender", "user_id"]).or_else(|| text(d, &["sender", "id"]));
    let badges = d["sender"]["identity"]["badges"].as_array();
    let has =
        |role: &str| badges.is_some_and(|badges| badges.iter().any(|badge| badge["type"] == role));
    let numeric_author_id = author_id.as_deref().and_then(|id| id.parse::<u64>().ok());
    let roles = ChatRoles {
        // Solo la insignia: el id propio es el de la cuenta de la sesión, que puede ser un bot o un
        // moderador y no el dueño del canal (diseño 007).
        broadcaster: has("broadcaster"),
        moderator: has("moderator"),
        vip: has("vip"),
        subscriber: has("subscriber"),
    };
    let is_self = numeric_author_id
        .zip(self_user_id)
        .map(|(author_id, self_id)| author_id == self_id);
    let content = text(d, &["content"])?;
    Some(EventKind::Chat(ChatMessage {
        id: MessageId::new(id),
        author: User::new(author),
        author_id,
        roles,
        is_self,
        emotes: emotes(&content),
        color: color(d),
        text: content,
    }))
}

/// Prefijo de las marcas de emote que Kick escribe dentro del texto: `[emote:<id>:<nombre>]`.
const EMOTE_MARK: &str = "[emote:";

/// Emotes del texto, con la posición en bytes de cada marca completa.
///
/// Una marca mal formada (id no numérico, sin nombre o sin cierre) se salta sin afectar a las demás.
/// El texto del mensaje no se modifica: quien lo muestre decide cómo sustituir cada marca.
fn emotes(content: &str) -> Vec<ChatEmote> {
    let mut emotes = Vec::new();
    let mut from = 0;
    while let Some(found) = content[from..].find(EMOTE_MARK) {
        let start = from + found;
        let body = start + EMOTE_MARK.len();
        // Se continúa justo después de `[emote:`, para que una marca rota no oculte la siguiente.
        from = body;
        let Some(close) = content[body..].find(']') else {
            break;
        };
        let end = body + close + 1;
        let Some((id, name)) = content[body..end - 1].split_once(':') else {
            continue;
        };
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) || name.is_empty() {
            continue;
        }
        emotes.push(ChatEmote {
            id: id.to_owned(),
            text: name.to_owned(),
            start,
            end,
        });
        from = end;
    }
    emotes
}

/// Color del nombre del autor si es de la forma `#rrggbb`; cualquier otra cosa se ignora.
fn color(d: &Value) -> Option<String> {
    let color = d["sender"]["identity"]["color"].as_str()?;
    let digits = color.strip_prefix('#')?;
    (digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit())).then(|| color.to_owned())
}

/// `PollUpdateEvent`: `{ "poll": { "title", "options": [{ "label", "votes" }], "duration", "remaining" } }`.
/// Kick repite el evento con cada voto; sin pregunta o sin opciones no hay nada que mostrar.
fn poll_updated(d: &Value) -> Option<EventKind> {
    let poll = if d["poll"].is_object() { &d["poll"] } else { d };
    let options: Vec<PollOption> = poll["options"]
        .as_array()?
        .iter()
        .filter_map(|option| {
            Some(PollOption {
                label: text(option, &["label"]).or_else(|| text(option, &["title"]))?,
                votes: option["votes"].as_u64().unwrap_or(0),
            })
        })
        .collect();
    if options.is_empty() {
        return None;
    }
    Some(EventKind::PollUpdated(PollSnapshot {
        title: text(poll, &["title"])?,
        options,
        duration_seconds: poll["duration"].as_u64().map(saturating_u32),
        remaining_seconds: poll["remaining"].as_u64().map(saturating_u32),
    }))
}

/// `PinnedMessageCreatedEvent`. Kick lo manda con el mensaje dentro de `pinned_message.message`, o con
/// el contenido en `content` (texto u objeto) y el autor en `sender`; se aceptan las tres formas.
fn pinned_created(d: &Value) -> Option<EventKind> {
    let pinned = if d["pinned_message"].is_object() {
        &d["pinned_message"]
    } else {
        d
    };
    let (content, sender) = if pinned["message"].is_object() {
        let message = &pinned["message"];
        let sender = if message["sender"].is_object() {
            &message["sender"]
        } else {
            &pinned["sender"]
        };
        (text(message, &["content"]), sender)
    } else if pinned["content"].is_object() {
        let inner = &pinned["content"];
        let sender = if inner["sender"].is_object() {
            &inner["sender"]
        } else {
            &pinned["sender"]
        };
        (text(inner, &["content"]), sender)
    } else {
        (
            text(pinned, &["content"]).or_else(|| text(pinned, &["message"])),
            &pinned["sender"],
        )
    };
    let author = text(sender, &["username"]).or_else(|| text(sender, &["slug"]));
    Some(EventKind::PinnedMessageUpdated(PinnedMessage {
        author: User::new(author.unwrap_or_default()),
        text: plain_text(&content?),
    }))
}

/// El texto de un mensaje de Kick sin las marcas de emote: `[emote:123:Kappa]` pasa a `Kappa`.
fn plain_text(content: &str) -> String {
    let mut out = String::with_capacity(content.len());
    let mut rest = content;
    while let Some(start) = rest.find("[emote:") {
        out.push_str(&rest[..start]);
        let after = &rest[start + "[emote:".len()..];
        match after.find(']') {
            Some(end) => {
                out.push_str(after[..end].split(':').nth(1).unwrap_or_default());
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

fn message_deleted(d: &Value) -> Option<EventKind> {
    let id = text(d, &["message", "id"]).or_else(|| text(d, &["id"]))?;
    Some(EventKind::ChatMessageDeleted {
        id: MessageId::new(id),
    })
}

fn user_banned(d: &Value) -> Option<EventKind> {
    Some(EventKind::UserBanned {
        user: User::new(text(d, &["user", "username"])?),
        by: text(d, &["banned_by", "username"]).map(User::new),
        permanent: d["permanent"].as_bool().unwrap_or(false),
    })
}

fn subscription(d: &Value) -> Option<EventKind> {
    Some(EventKind::Subscription {
        user: User::new(text(d, &["username"])?),
        months: saturating_u32(d["months"].as_u64().unwrap_or(1)),
    })
}

fn gifted_subs(d: &Value) -> Option<EventKind> {
    let count = d["gifted_usernames"].as_array().map_or(0, Vec::len);
    Some(EventKind::GiftedSubs {
        gifter: User::new(text(d, &["gifter_username"])?),
        count: saturating_u32(count as u64),
    })
}

fn reward(d: &Value) -> Option<EventKind> {
    Some(EventKind::RewardRedeemed {
        user: User::new(text(d, &["username"])?),
        title: text(d, &["reward_title"])?,
        input: text(d, &["user_input"]),
    })
}

fn followers(d: &Value) -> Option<EventKind> {
    Some(EventKind::FollowersUpdated {
        count: d["followersCount"].as_u64()?,
    })
}

/// Longitud máxima del tipo de meta que se anota en el registro.
const GOAL_TYPE_LOG_CHARS: usize = 32;

/// Progreso de una meta del canal. En el contraste del 2026-11-29 el total de seguidores llegó así y
/// no como `FollowersUpdated`: una meta de seguidores que cuenta desde la creación del canal tiene como
/// valor actual el total de seguidores. Cualquier otra meta (otro tipo, o que no cuente desde la
/// creación) no se traduce: su valor no es el total.
fn goal_followers(d: &Value) -> Option<EventKind> {
    let kind = d["type"].as_str()?;
    if !kind.eq_ignore_ascii_case("followers") {
        // El tipo de una meta es un valor fijo de Kick, no un dato de nadie: se anota para saber cuáles hay.
        log::debug!(
            "kick: meta de otro tipo sin traducir: {}",
            kind.chars().take(GOAL_TYPE_LOG_CHARS).collect::<String>()
        );
        return None;
    }
    if d["count_from_creation"].as_bool() != Some(true) {
        return None;
    }
    Some(EventKind::FollowersUpdated {
        count: d["current_value"].as_u64()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const AT: Timestamp = Timestamp::from_unix_ms(1_700);

    fn publication(event: &str, data: Value) -> Value {
        json!({ "data": { "event": event, "data": data } })
    }

    fn user(name: &str) -> User {
        User::new(name)
    }

    #[test]
    fn chat_como_cadena_json_y_como_objeto_con_su_id() {
        let body = json!({ "id": "m-1", "content": "hola", "sender": { "username": "ana" } });
        let expected = EventKind::Chat(ChatMessage {
            id: MessageId::new("m-1"),
            author: user("ana"),
            author_id: None,
            roles: ChatRoles::default(),
            is_self: None,
            text: "hola".to_owned(),
            emotes: Vec::new(),
            color: None,
        });

        let como_objeto = publication("App\\Events\\ChatMessageEvent", body.clone());
        let como_cadena = publication("App\\Events\\ChatMessageEvent", json!(body.to_string()));

        assert_eq!(
            event_from_publication(&como_objeto, AT),
            Some(expected.clone())
        );
        assert_eq!(event_from_publication(&como_cadena, AT), Some(expected));
    }

    /// Traduce un mensaje de chat de Kick con el texto y el color dados.
    fn chat_with(content: &str, color: Value) -> ChatMessage {
        let body = json!({
            "id": "m-1",
            "content": content,
            "sender": { "username": "ana", "identity": { "color": color, "badges": [] } }
        });
        match event_from_publication(&publication("App\\Events\\ChatMessageEvent", body), AT) {
            Some(EventKind::Chat(message)) => message,
            other => panic!("se esperaba un mensaje de chat, llegó {other:?}"),
        }
    }

    #[test]
    fn las_marcas_de_emote_se_traducen_con_desplazamientos_en_bytes_y_el_texto_no_cambia() {
        let content = "héllo [emote:37226:KEKW] y [emote:1:Pog]!";
        let message = chat_with(content, json!("#DEB2FF"));

        assert_eq!(message.text, content);
        assert_eq!(message.color.as_deref(), Some("#DEB2FF"));
        let spans: Vec<(&str, &str, &str)> = message
            .emotes
            .iter()
            .map(|e| {
                (
                    e.id.as_str(),
                    e.text.as_str(),
                    &message.text[e.start..e.end],
                )
            })
            .collect();
        assert_eq!(
            spans,
            [
                ("37226", "KEKW", "[emote:37226:KEKW]"),
                ("1", "Pog", "[emote:1:Pog]")
            ]
        );
        // «é» ocupa dos bytes: la primera marca empieza en el byte 7, no en el carácter 6.
        assert_eq!(message.emotes[0].start, 7);
    }

    #[test]
    fn las_marcas_mal_formadas_y_los_colores_raros_se_ignoran() {
        for content in [
            "[emote:abc:KEKW]", // el id no es numérico
            "[emote::KEKW]",    // sin id
            "[emote:12:]",      // sin nombre
            "[emote:12:KEKW",   // sin cierre
            "[emote:12 KEKW]",  // sin segundo dos puntos
            "emote:12:KEKW]",   // sin apertura
        ] {
            assert!(
                chat_with(content, json!(null)).emotes.is_empty(),
                "{content}"
            );
        }
        for color in [
            json!(""),
            json!("blue"),
            json!("#12345"),
            json!("#12345z"),
            json!(7),
        ] {
            assert_eq!(chat_with("hola", color).color, None);
        }
        // Una marca rota no impide ver la siguiente, que sí está bien formada.
        let message = chat_with("[emote:x:a] [emote:9:ok]", json!(null));
        assert_eq!(message.emotes.len(), 1);
        assert_eq!(message.emotes[0].id, "9");
    }

    #[test]
    fn chat_mapea_user_id_roles_documentados_y_autoria_conocida() {
        let body = json!({
            "id": "m-1",
            "content": "!hola",
            "sender": {
                "user_id": 42,
                "username": "ana",
                "identity": { "badges": [
                    { "type": "moderator", "text": "Moderator" },
                    { "type": "vip", "text": "VIP" },
                    { "type": "subscriber", "text": "Subscriber", "count": 3 },
                    { "type": "sub_gifter", "text": "Sub Gifter" }
                ] }
            }
        });
        let expected = EventKind::Chat(ChatMessage {
            id: MessageId::new("m-1"),
            author: user("ana"),
            author_id: Some("42".to_owned()),
            roles: ChatRoles {
                broadcaster: false,
                moderator: true,
                vip: true,
                subscriber: true,
            },
            is_self: Some(true),
            text: "!hola".to_owned(),
            emotes: Vec::new(),
            color: None,
        });

        assert_eq!(
            event_from_publication_with_user_id(
                &publication("ChatMessageEvent", body),
                AT,
                Some(42),
            ),
            Some(expected)
        );
    }

    #[test]
    fn el_rol_de_broadcaster_viene_de_la_insignia_y_no_de_ser_la_cuenta_propia() {
        let chat = |sender: Value, own: Option<u64>| {
            let body = json!({ "id": "m-3", "content": "hola", "sender": sender });
            let Some(EventKind::Chat(message)) = event_from_publication_with_user_id(
                &publication("ChatMessageEvent", body),
                AT,
                own,
            ) else {
                panic!("debía ser un chat");
            };
            message
        };

        // La cuenta de la sesión, sin la insignia, no es la dueña del canal.
        let own = chat(json!({ "user_id": 42, "username": "bot" }), Some(42));
        assert_eq!(own.is_self, Some(true));
        assert!(!own.roles.broadcaster);

        // Con la insignia sí lo es, sea o no la cuenta propia.
        let owner = chat(
            json!({ "user_id": 7, "username": "ana",
                    "identity": { "badges": [{ "type": "broadcaster" }] } }),
            Some(42),
        );
        assert_eq!(owner.is_self, Some(false));
        assert!(owner.roles.broadcaster);
    }

    #[test]
    fn chat_del_feed_con_sender_id_conoce_al_autor() {
        let body = json!({
            "id": "m-2",
            "content": "!ping hola",
            "sender": { "id": 77, "username": "ana", "identity": { "badges": [] } }
        });
        let Some(EventKind::Chat(message)) = event_from_publication_with_user_id(
            &publication("ChatMessageEvent", body),
            AT,
            Some(42),
        ) else {
            panic!("debía ser un chat");
        };

        assert_eq!(message.author_id.as_deref(), Some("77"));
        assert_eq!(message.is_self, Some(false));
        assert_eq!(message.roles, ChatRoles::default());
    }

    #[test]
    fn chat_desconocido_no_infiere_roles_ni_autoria() {
        let body = json!({
            "id": "m-1",
            "content": "hola",
            "sender": { "username": "ana", "user_id": 43, "identity": {
                "badges": [{ "type": "custom", "text": "moderator" }]
            } }
        });
        let Some(EventKind::Chat(message)) =
            event_from_publication_with_user_id(&publication("ChatMessageEvent", body), AT, None)
        else {
            panic!("debía ser un chat");
        };

        assert_eq!(message.author_id.as_deref(), Some("43"));
        assert_eq!(message.roles, ChatRoles::default());
        assert_eq!(message.is_self, None);
    }

    #[test]
    fn un_chat_sin_id_recibe_uno_fabricado_con_el_autor_y_la_hora() {
        let body = json!({ "content": "hola", "sender": { "username": "ana" } });
        let Some(EventKind::Chat(message)) =
            event_from_publication(&publication("ChatMessageEvent", body), AT)
        else {
            panic!("debía ser un chat");
        };
        assert!(
            message.id.as_str().starts_with("ana@1700#"),
            "{:?}",
            message.id
        );
    }

    #[test]
    fn dos_chats_sin_id_del_mismo_autor_y_milisegundo_no_comparten_id() {
        let chat = || {
            let body = json!({ "content": "hola", "sender": { "username": "ana" } });
            let Some(EventKind::Chat(message)) =
                event_from_publication(&publication("ChatMessageEvent", body), AT)
            else {
                panic!("debía ser un chat");
            };
            message.id
        };

        assert_ne!(chat(), chat());
    }

    #[test]
    fn un_borrado_usa_el_mismo_id_que_el_chat() {
        let anidado = json!({ "message": { "id": "m-1" } });
        let plano = json!({ "id": "m-1" });
        let expected = EventKind::ChatMessageDeleted {
            id: MessageId::new("m-1"),
        };
        assert_eq!(translate("MessageDeletedEvent", &anidado, AT), expected);
        assert_eq!(translate("MessageDeletedEvent", &plano, AT), expected);
    }

    #[test]
    fn acepta_el_nombre_con_o_sin_espacio_de_nombres() {
        let data = json!({ "username": "luis", "months": 3 });
        let esperado = EventKind::Subscription {
            user: user("luis"),
            months: 3,
        };
        assert_eq!(translate("SubscriptionEvent", &data, AT), esperado);
        assert_eq!(
            translate("App\\Events\\SubscriptionEvent", &data, AT),
            esperado
        );
    }

    #[test]
    fn una_suscripcion_sin_meses_cuenta_uno() {
        let data = json!({ "username": "luis" });
        assert_eq!(
            translate("SubscriptionEvent", &data, AT),
            EventKind::Subscription {
                user: user("luis"),
                months: 1
            }
        );
    }

    #[test]
    fn interpreta_regalos_recompensas_y_bans() {
        let regalo = json!({ "gifter_username": "ana", "gifted_usernames": ["a", "b", "c"] });
        assert_eq!(
            translate("GiftedSubscriptionsEvent", &regalo, AT),
            EventKind::GiftedSubs {
                gifter: user("ana"),
                count: 3
            }
        );

        let premio = json!({ "username": "bob", "reward_title": "Agua", "user_input": "ya" });
        assert_eq!(
            translate("RewardRedeemedEvent", &premio, AT),
            EventKind::RewardRedeemed {
                user: user("bob"),
                title: "Agua".to_owned(),
                input: Some("ya".to_owned())
            }
        );

        let ban = json!({
            "user": { "username": "spam" },
            "banned_by": { "username": "mod" },
            "permanent": true
        });
        assert_eq!(
            translate("UserBannedEvent", &ban, AT),
            EventKind::UserBanned {
                user: user("spam"),
                by: Some(user("mod")),
                permanent: true
            }
        );
    }

    #[test]
    fn interpreta_seguidores_y_el_estado_del_directo() {
        assert_eq!(
            translate("FollowersUpdated", &json!({ "followersCount": 42 }), AT),
            EventKind::FollowersUpdated { count: 42 }
        );
        let live = json!({ "livestream": { "session_title": "Hoy jugamos" } });
        assert_eq!(
            translate("StreamerIsLive", &live, AT),
            EventKind::StreamStarted {
                title: Some("Hoy jugamos".to_owned())
            }
        );
        assert_eq!(
            translate("StopStreamBroadcast", &json!({}), AT),
            EventKind::StreamEnded
        );
    }

    #[test]
    fn evento_desconocido_o_incompleto_llega_como_unknown_con_su_nombre() {
        assert_eq!(
            translate("App\\Events\\AlgoNuevoEvent", &json!({}), AT),
            EventKind::Unknown {
                name: "AlgoNuevoEvent".to_owned()
            }
        );
        assert_eq!(
            translate("ChatMessageEvent", &json!({ "content": "sin autor" }), AT),
            EventKind::Unknown {
                name: "ChatMessageEvent".to_owned()
            }
        );
    }

    #[test]
    fn un_contenido_que_no_es_json_no_rompe_la_traduccion() {
        let publicacion = publication("ChatMessageEvent", json!("esto { no es json"));
        assert_eq!(
            event_from_publication(&publicacion, AT),
            Some(EventKind::Unknown {
                name: "ChatMessageEvent".to_owned()
            })
        );
    }

    #[test]
    fn los_eventos_que_syon_no_modela_se_omiten_en_lugar_de_llegar_como_desconocidos() {
        for name in ["ChatroomClearEvent", "App\\Events\\ChatroomClearEvent"] {
            let publicacion = publication(name, json!({}));
            assert_eq!(event_from_publication(&publicacion, AT), None, "{name}");
        }
        let nuevo = publication("AlgoNuevoEvent", json!({}));
        assert_eq!(
            event_from_publication(&nuevo, AT),
            Some(EventKind::Unknown {
                name: "AlgoNuevoEvent".to_owned()
            })
        );
    }

    #[test]
    fn la_encuesta_de_kick_se_traduce_con_sus_opciones_y_tiempos() {
        let datos = json!({ "poll": {
            "title": "¿Qué juego?",
            "options": [
                { "id": 1, "label": "Hades", "votes": 5 },
                { "id": 2, "label": "Celeste" }
            ],
            "duration": 60,
            "remaining": 42,
            "result_display_duration": 15
        } });
        let publicacion = publication("App\\Events\\PollUpdateEvent", datos);
        assert_eq!(
            event_from_publication(&publicacion, AT),
            Some(EventKind::PollUpdated(PollSnapshot {
                title: "¿Qué juego?".to_owned(),
                options: vec![
                    PollOption {
                        label: "Hades".to_owned(),
                        votes: 5
                    },
                    PollOption {
                        label: "Celeste".to_owned(),
                        votes: 0
                    },
                ],
                duration_seconds: Some(60),
                remaining_seconds: Some(42),
            }))
        );
        let borrada = publication("PollDeleteEvent", json!({}));
        assert_eq!(
            event_from_publication(&borrada, AT),
            Some(EventKind::PollDeleted)
        );
        // Sin opciones no hay nada que mostrar: llega como desconocido, no como una encuesta vacía.
        let vacia = publication(
            "PollUpdateEvent",
            json!({ "poll": { "title": "x", "options": [] } }),
        );
        assert!(matches!(
            event_from_publication(&vacia, AT),
            Some(EventKind::Unknown { .. })
        ));
    }

    #[test]
    fn el_mensaje_fijado_de_kick_se_acepta_en_sus_tres_formas() {
        let esperado = Some(EventKind::PinnedMessageUpdated(PinnedMessage {
            author: User::new("Luna"),
            text: "Hola Kappa a todos".to_owned(),
        }));
        let formas = [
            json!({ "message": { "content": "Hola [emote:37226:Kappa] a todos", "sender": { "username": "Luna" } } }),
            json!({ "pinned_message": { "content": { "content": "Hola Kappa a todos", "sender": { "slug": "Luna" } } } }),
            json!({ "content": "Hola Kappa a todos", "sender": { "username": "Luna" } }),
        ];
        for datos in formas {
            let publicacion = publication("App\\Events\\PinnedMessageCreatedEvent", datos.clone());
            assert_eq!(
                event_from_publication(&publicacion, AT),
                esperado,
                "{datos}"
            );
        }
        let retirado = publication("PinnedMessageDeletedEvent", json!({}));
        assert_eq!(
            event_from_publication(&retirado, AT),
            Some(EventKind::PinnedMessageCleared)
        );
    }

    #[test]
    fn plain_text_sustituye_las_marcas_de_emote_por_su_nombre() {
        assert_eq!(
            plain_text("a [emote:1:Kappa] b [emote:2:LUL]"),
            "a Kappa b LUL"
        );
        assert_eq!(plain_text("sin marcas"), "sin marcas");
        assert_eq!(plain_text("roto [emote:1:Kappa"), "roto [emote:1:Kappa");
    }

    #[test]
    fn publicacion_sin_evento_se_ignora() {
        assert_eq!(event_from_publication(&json!({ "data": {} }), AT), None);
    }

    #[test]
    fn los_numeros_enormes_se_saturan_en_lugar_de_fallar() {
        let data = json!({ "username": "luis", "months": u64::MAX });
        assert_eq!(
            translate("SubscriptionEvent", &data, AT),
            EventKind::Subscription {
                user: user("luis"),
                months: u32::MAX
            }
        );
    }

    #[test]
    fn una_meta_de_seguidores_desde_la_creacion_da_el_total_de_seguidores() {
        let goal = json!({
            "id": "g-1", "type": "followers", "status": "active",
            "count_from_creation": true, "current_value": 238, "target_value": 300
        });
        assert_eq!(
            translate("GoalProgressUpdateEvent", &goal, AT),
            EventKind::FollowersUpdated { count: 238 }
        );
        let upper = json!({ "type": "Followers", "count_from_creation": true, "current_value": 5 });
        assert_eq!(
            translate("GoalProgressUpdateEvent", &upper, AT),
            EventKind::FollowersUpdated { count: 5 }
        );
    }

    #[test]
    fn otras_metas_o_datos_incompletos_no_se_traducen() {
        let unknown = |name: &str| EventKind::Unknown {
            name: name.to_owned(),
        };
        for goal in [
            json!({ "type": "subscribers", "count_from_creation": true, "current_value": 3 }),
            json!({ "type": "followers", "count_from_creation": false, "current_value": 3 }),
            json!({ "type": "followers", "current_value": 3 }),
            json!({ "type": "followers", "count_from_creation": true }),
            json!({ "type": "followers", "count_from_creation": true, "current_value": "3" }),
            json!({ "count_from_creation": true, "current_value": 3 }),
        ] {
            assert_eq!(
                translate("GoalProgressUpdateEvent", &goal, AT),
                unknown("GoalProgressUpdateEvent"),
                "{goal}"
            );
        }
    }

    #[test]
    fn la_forma_conserva_campos_y_numeros_pero_no_textos() {
        let data = json!({
            "goal": { "current": 10, "target": null, "done": false },
            "user": { "username": "ana_secreta", "id": 77 },
            "names": ["bob", "eva", "zoe", "lia"],
            "note": "mensaje privado"
        });
        let text = shape(&data);
        assert!(text.contains(r#""current":10"#), "{text}");
        assert!(text.contains(r#""target":null"#), "{text}");
        assert!(text.contains(r#""done":false"#), "{text}");
        assert!(text.contains(r#""id":77"#), "{text}");
        assert!(text.contains("<texto de 11 caracteres>"), "{text}");
        assert!(text.contains("…y 2 más"), "{text}");
        for secret in ["ana_secreta", "mensaje privado", "bob", "eva"] {
            assert!(!text.contains(secret), "{secret} en {text}");
        }
    }

    #[test]
    fn la_forma_se_acota_en_profundidad_y_en_tamano() {
        let deep = json!({"a": {"b": {"c": {"d": {"e": {"f": 1}}}}}});
        assert!(shape(&deep).contains('…'));
        let wide: serde_json::Map<String, Value> = (0..200)
            .map(|i| (format!("campo_{i:03}"), json!(i)))
            .collect();
        let text = shape(&Value::Object(wide));
        assert!(
            text.chars().count() <= SHAPE_MAX_CHARS + 1,
            "{}",
            text.len()
        );
        assert!(text.ends_with('…'));
    }
}
