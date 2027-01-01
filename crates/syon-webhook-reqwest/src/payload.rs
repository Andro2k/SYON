//! Cuerpo de la petición: el sobre genérico de SYON y la inserción de Discord.

use serde_json::{Map, Value, json};
use syon_app::{WebhookEvent, WebhookEventType, WebhookPlatform, WebhookValue};

/// Versión del sobre genérico.
const SCHEMA_VERSION: u32 = 1;
/// Máximo de caracteres de la descripción de una inserción de Discord.
const DESCRIPTION_MAX: usize = 2000;
/// Máximo de caracteres del valor de un campo de Discord (su límite).
const FIELD_VALUE_MAX: usize = 1024;

fn json_value(value: &WebhookValue) -> Value {
    match value {
        WebhookValue::Text(text) => Value::String(text.clone()),
        WebhookValue::Number(number) => Value::from(*number),
    }
}

/// Sobre `{schema_version, id, type, platform, timestamp, data}` en JSON.
pub(crate) fn generic_body(event: &WebhookEvent) -> Vec<u8> {
    let data: Map<String, Value> = event
        .data
        .iter()
        .map(|(key, value)| ((*key).to_owned(), json_value(value)))
        .collect();
    json!({
        "schema_version": SCHEMA_VERSION,
        "id": event.id,
        "type": event.kind.as_str(),
        "platform": event.platform.as_str(),
        "timestamp": event.timestamp_ms,
        "data": data,
    })
    .to_string()
    .into_bytes()
}

/// Recorta a `max` caracteres, marcando el corte con `…`.
fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(max.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

const fn title(kind: WebhookEventType) -> &'static str {
    match kind {
        WebhookEventType::Subscription => "Nueva suscripción",
        WebhookEventType::SubGift => "Suscripciones regaladas",
        WebhookEventType::Follow => "Nuevo seguidor",
        WebhookEventType::Followers => "Seguidores del canal",
        WebhookEventType::Reward => "Recompensa canjeada",
        WebhookEventType::StreamStarted => "Directo iniciado",
        WebhookEventType::StreamEnded => "Directo terminado",
        WebhookEventType::Chat => "Mensaje de chat",
        WebhookEventType::Music => "Música",
        WebhookEventType::Test => "Prueba de SYON",
    }
}

const fn color(kind: WebhookEventType) -> u32 {
    match kind {
        WebhookEventType::Subscription => 0x9146FF,
        WebhookEventType::SubGift => 0xE91E63,
        WebhookEventType::Follow => 0x2ECC71,
        WebhookEventType::Followers => 0x1ABC9C,
        WebhookEventType::Reward => 0xF1C40F,
        WebhookEventType::StreamStarted => 0x3498DB,
        WebhookEventType::StreamEnded => 0x95A5A6,
        WebhookEventType::Chat => 0x7F8C8D,
        WebhookEventType::Music => 0x9B59B6,
        WebhookEventType::Test => 0xE67E22,
    }
}

const fn platform_label(platform: WebhookPlatform) -> &'static str {
    match platform {
        WebhookPlatform::Kick => "Kick",
        WebhookPlatform::Twitch => "Twitch",
        WebhookPlatform::YouTube => "YouTube",
        WebhookPlatform::App => "SYON",
    }
}

/// Clave de `data` que Discord muestra como descripción en lugar de como campo.
const fn description_key(kind: WebhookEventType) -> Option<&'static str> {
    match kind {
        WebhookEventType::Chat | WebhookEventType::Reward | WebhookEventType::Test => {
            Some("message")
        }
        _ => None,
    }
}

/// Nombre del campo de Discord para una clave de `data`; `None` si no se muestra.
fn field_label(kind: WebhookEventType, key: &str) -> Option<&str> {
    match key {
        "message_id" => None,
        "username" if kind == WebhookEventType::SubGift => Some("Regalado por"),
        "username" => Some("Usuario"),
        "months" => Some("Meses"),
        "count" if kind == WebhookEventType::Followers => Some("Total"),
        "count" => Some("Cantidad"),
        "title" if kind == WebhookEventType::Reward => Some("Recompensa"),
        "title" if kind == WebhookEventType::Music => Some("Canción"),
        "title" => Some("Título"),
        "artist" => Some("Artista"),
        other => Some(other),
    }
}

fn text_of(value: &WebhookValue) -> String {
    match value {
        WebhookValue::Text(text) => text.trim().to_owned(),
        WebhookValue::Number(number) => number.to_string(),
    }
}

/// Inserción de Discord: título y color por tipo, campos, descripción de hasta 2000 caracteres y
/// `allowed_mentions` vacío para que un mensaje del chat no mencione a nadie.
pub(crate) fn discord_body(event: &WebhookEvent) -> Vec<u8> {
    let description_key = description_key(event.kind);
    let mut fields = vec![json!({
        "name": "Plataforma",
        "value": platform_label(event.platform),
        "inline": true,
    })];
    let mut description = None;
    for (key, value) in &event.data {
        let text = text_of(value);
        if text.is_empty() {
            continue;
        }
        if Some(*key) == description_key {
            description = Some(truncate(&text, DESCRIPTION_MAX));
            continue;
        }
        if let Some(label) = field_label(event.kind, key) {
            fields.push(json!({
                "name": label,
                "value": truncate(&text, FIELD_VALUE_MAX),
                "inline": true,
            }));
        }
    }
    let mut embed = json!({
        "title": title(event.kind),
        "color": color(event.kind),
        "fields": fields,
    });
    if let (Some(description), Some(object)) = (description, embed.as_object_mut()) {
        object.insert("description".to_owned(), Value::String(description));
    }
    json!({
        "username": "SYON",
        "allowed_mentions": { "parse": [] },
        "embeds": [embed],
    })
    .to_string()
    .into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(
        kind: WebhookEventType,
        platform: WebhookPlatform,
        data: Vec<(&'static str, WebhookValue)>,
    ) -> WebhookEvent {
        WebhookEvent {
            id: "0123456789abcdef0123456789abcdef".to_owned(),
            kind,
            platform,
            timestamp_ms: 1_764_890_000_000,
            data,
        }
    }

    fn text(value: &str) -> WebhookValue {
        WebhookValue::Text(value.to_owned())
    }

    fn parsed(body: &[u8]) -> Value {
        serde_json::from_slice(body).unwrap()
    }

    #[test]
    fn el_sobre_generico_lleva_version_id_tipo_plataforma_marca_y_datos() {
        let body = generic_body(&event(
            WebhookEventType::Subscription,
            WebhookPlatform::Twitch,
            vec![
                ("username", text("ana")),
                ("months", WebhookValue::Number(3)),
            ],
        ));
        assert_eq!(
            parsed(&body),
            json!({
                "schema_version": 1,
                "id": "0123456789abcdef0123456789abcdef",
                "type": "subscription",
                "platform": "twitch",
                "timestamp": 1_764_890_000_000_i64,
                "data": { "username": "ana", "months": 3 },
            })
        );
    }

    #[test]
    fn el_sobre_generico_sin_datos_lleva_un_objeto_vacio() {
        let body = generic_body(&event(
            WebhookEventType::StreamEnded,
            WebhookPlatform::Kick,
            Vec::new(),
        ));
        assert_eq!(parsed(&body)["data"], json!({}));
    }

    #[test]
    fn el_sobre_generico_conserva_el_texto_tal_cual() {
        let body = generic_body(&event(
            WebhookEventType::Chat,
            WebhookPlatform::Kick,
            vec![("message", text("  hola \"mundo\" 🎉\n@everyone "))],
        ));
        assert_eq!(
            parsed(&body)["data"]["message"],
            json!("  hola \"mundo\" 🎉\n@everyone ")
        );
    }

    #[test]
    fn discord_no_menciona_a_nadie_y_pone_el_mensaje_como_descripcion() {
        let body = discord_body(&event(
            WebhookEventType::Chat,
            WebhookPlatform::Kick,
            vec![
                ("username", text("ana")),
                ("message", text("hola @everyone")),
                ("message_id", text("m1")),
            ],
        ));
        let json = parsed(&body);
        assert_eq!(json["allowed_mentions"], json!({ "parse": [] }));
        assert_eq!(json["username"], "SYON");
        let embed = &json["embeds"][0];
        assert_eq!(embed["title"], "Mensaje de chat");
        assert_eq!(embed["description"], "hola @everyone");
        let fields = embed["fields"].as_array().unwrap();
        let names: Vec<_> = fields.iter().map(|f| f["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["Plataforma", "Usuario"]);
        assert_eq!(fields[0]["value"], "Kick");
        assert_eq!(fields[1]["value"], "ana");
    }

    #[test]
    fn discord_recorta_la_descripcion_a_2000_caracteres_sin_partir_uno() {
        let long = "ñ".repeat(2500);
        let body = discord_body(&event(
            WebhookEventType::Chat,
            WebhookPlatform::Twitch,
            vec![("message", text(&long))],
        ));
        let description = parsed(&body)["embeds"][0]["description"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_eq!(description.chars().count(), DESCRIPTION_MAX);
        assert!(description.ends_with('…'));
        assert!(description.starts_with("ññññ"));
    }

    #[test]
    fn discord_recorta_el_valor_de_un_campo_a_1024_caracteres() {
        let body = discord_body(&event(
            WebhookEventType::Music,
            WebhookPlatform::App,
            vec![("title", text("t")), ("artist", text(&"a".repeat(3000)))],
        ));
        let fields = parsed(&body)["embeds"][0]["fields"].clone();
        let artist = fields
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["name"] == "Artista")
            .unwrap()["value"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_eq!(artist.chars().count(), FIELD_VALUE_MAX);
    }

    #[test]
    fn un_texto_que_cabe_no_se_recorta() {
        assert_eq!(truncate("hola", 4), "hola");
        assert_eq!(truncate("holas", 4), "hol…");
        assert_eq!(truncate("", 4), "");
    }

    #[test]
    fn discord_omite_la_descripcion_si_el_mensaje_esta_vacio() {
        let body = discord_body(&event(
            WebhookEventType::Reward,
            WebhookPlatform::Kick,
            vec![
                ("username", text("ana")),
                ("title", text("Hidratarse")),
                ("message", text("   ")),
            ],
        ));
        let embed = parsed(&body)["embeds"][0].clone();
        assert!(embed.get("description").is_none());
        let names: Vec<_> = embed["fields"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["name"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(names, ["Plataforma", "Usuario", "Recompensa"]);
    }

    #[test]
    fn discord_nombra_los_campos_segun_el_tipo() {
        let gift = parsed(&discord_body(&event(
            WebhookEventType::SubGift,
            WebhookPlatform::Kick,
            vec![
                ("username", text("ana")),
                ("count", WebhookValue::Number(5)),
            ],
        )));
        let followers = parsed(&discord_body(&event(
            WebhookEventType::Followers,
            WebhookPlatform::Kick,
            vec![("count", WebhookValue::Number(1234))],
        )));
        let name = |json: &Value, index: usize| json["embeds"][0]["fields"][index]["name"].clone();
        assert_eq!(name(&gift, 1), "Regalado por");
        assert_eq!(name(&gift, 2), "Cantidad");
        assert_eq!(gift["embeds"][0]["fields"][2]["value"], "5");
        assert_eq!(name(&followers, 1), "Total");
        assert_eq!(followers["embeds"][0]["fields"][1]["value"], "1234");
    }

    #[test]
    fn discord_da_a_cada_tipo_su_titulo_y_color() {
        let mut titles = std::collections::BTreeSet::new();
        let mut colors = std::collections::BTreeSet::new();
        for kind in syon_app::SUBSCRIBABLE_WEBHOOK_EVENTS
            .into_iter()
            .chain([WebhookEventType::Test])
        {
            let json = parsed(&discord_body(&event(
                kind,
                WebhookPlatform::Kick,
                Vec::new(),
            )));
            let embed = &json["embeds"][0];
            assert!(titles.insert(embed["title"].as_str().unwrap().to_owned()));
            assert!(colors.insert(embed["color"].as_u64().unwrap()));
            assert_eq!(embed["fields"].as_array().unwrap().len(), 1);
        }
        assert_eq!(titles.len(), 10);
    }

    #[test]
    fn la_plataforma_de_la_aplicacion_se_muestra_como_syon() {
        let json = parsed(&discord_body(&event(
            WebhookEventType::Test,
            WebhookPlatform::App,
            vec![("username", text("SYON")), ("message", text("Test ping"))],
        )));
        assert_eq!(json["embeds"][0]["fields"][0]["value"], "SYON");
        assert_eq!(json["embeds"][0]["description"], "Test ping");
    }
}
