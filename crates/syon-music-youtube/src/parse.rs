//! Interpretación tolerante de las respuestas de YouTube (como el ADR-0013): se leen solo los
//! campos que hacen falta, con `serde_json::Value`, y lo que falta se convierte en un error
//! tipado y no en un pánico. Nada de lo que se lee aquí se registra con direcciones.

use crate::profiles::THUMBNAIL_BASE;
use serde_json::Value;
use std::time::Duration;
use syon_app::{Track, TrackSourceError, VideoId};

/// Caracteres máximos del título y del artista que se conservan.
const MAX_TEXT_CHARS: usize = 150;
/// Bitrate por encima del cual se prefiere un formato más ligero, si lo hay.
const PREFERRED_MAX_BITRATE: u64 = 192_000;
/// Caracteres máximos del motivo que YouTube da cuando no deja reproducir.
const MAX_REASON_CHARS: usize = 80;

/// El nombre del artista sin el « - Topic» que YouTube añade a los canales que genera por su cuenta.
fn artist_name(name: &str) -> String {
    let name = name.trim();
    match name.strip_suffix(" - Topic") {
        Some(artist) if !artist.trim().is_empty() => artist.trim_end().to_owned(),
        _ => name.to_owned(),
    }
}

/// La dirección de la miniatura de un vídeo.
pub(crate) fn thumbnail_url(id: &VideoId) -> String {
    format!("{THUMBNAIL_BASE}/{id}/hqdefault.jpg")
}

/// Primera pista de una respuesta de búsqueda que tenga duración. Un directo no la tiene y se
/// salta, igual que un resultado que no sea un vídeo.
pub(crate) fn parse_search(response: &Value) -> Option<Track> {
    let mut found = None;
    visit_video_renderers(response, &mut |renderer| {
        if found.is_some() {
            return;
        }
        found = track_from_renderer(renderer);
    });
    found
}

/// Recorre la respuesta en profundidad y llama a `visit` con cada `videoRenderer`, en orden.
fn visit_video_renderers(value: &Value, visit: &mut dyn FnMut(&Value)) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                if key == "videoRenderer" {
                    visit(child);
                } else {
                    visit_video_renderers(child, visit);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                visit_video_renderers(item, visit);
            }
        }
        _ => {}
    }
}

fn track_from_renderer(renderer: &Value) -> Option<Track> {
    let id = VideoId::parse(renderer["videoId"].as_str()?)?;
    let duration = parse_clock(renderer["lengthText"]["simpleText"].as_str()?)?;
    let title = clean(&text_of(&renderer["title"])?)?;
    let artist = text_of(&renderer["ownerText"])
        .or_else(|| text_of(&renderer["longBylineText"]))
        .and_then(|text| clean(&text))
        .map(|text| artist_name(&text))
        .unwrap_or_default();
    Some(Track {
        thumbnail: Some(thumbnail_url(&id)),
        id,
        title,
        artist,
        duration,
    })
}

/// El texto de un campo de YouTube: `simpleText` o las `runs` unidas.
fn text_of(field: &Value) -> Option<String> {
    if let Some(text) = field["simpleText"].as_str() {
        return Some(text.to_owned());
    }
    let runs = field["runs"].as_array()?;
    let joined: String = runs.iter().filter_map(|run| run["text"].as_str()).collect();
    (!joined.is_empty()).then_some(joined)
}

/// Un reloj de YouTube, `3:45` o `1:02:03`, en una duración. Cero o ilegible, `None`.
fn parse_clock(text: &str) -> Option<Duration> {
    let mut seconds = 0u64;
    let mut parts = 0;
    for part in text.trim().split(':') {
        seconds = seconds
            .checked_mul(60)?
            .checked_add(part.trim().parse().ok()?)?;
        parts += 1;
    }
    ((2..=3).contains(&parts) && seconds > 0).then(|| Duration::from_secs(seconds))
}

/// Texto de una sola línea, sin caracteres de control y acotado; `None` si queda vacío.
fn clean(text: &str) -> Option<String> {
    let line: String = text
        .split(|c: char| c.is_control() || c.is_whitespace())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let line: String = line.chars().take(MAX_TEXT_CHARS).collect();
    (!line.is_empty()).then_some(line)
}

/// Lo que se necesita de la respuesta del reproductor: la pista y el formato de audio elegido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PlayerInfo {
    /// Datos de la pista.
    pub(crate) track: Track,
    /// El audio que se va a leer.
    pub(crate) stream: AudioStream,
}

/// Un formato de audio: con dirección directa o con la firma por descifrar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AudioStream {
    /// Dirección del audio, tal como la dio YouTube: todavía no se ha comprobado su host. Si
    /// [`Self::cipher`] no es `None`, le falta la firma.
    pub(crate) url: String,
    /// Tamaño anunciado en bytes, si lo dijo.
    pub(crate) content_length: Option<u64>,
    /// La firma que hay que descifrar con el script del reproductor y añadir a la dirección.
    pub(crate) cipher: Option<Cipher>,
}

/// La parte de un `signatureCipher` que el motor de JavaScript tiene que resolver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Cipher {
    /// La firma cifrada (`s`).
    pub(crate) signature: String,
    /// El nombre del parámetro de la dirección donde va la firma descifrada (`sp`).
    pub(crate) param: String,
}

/// Interpreta la respuesta del reproductor para `id`. Con `allow_cipher` también se admiten los
/// formatos con `signatureCipher`, que solo sirven si hay un script del reproductor con que
/// descifrarlos.
pub(crate) fn parse_player(
    id: &VideoId,
    response: &Value,
    allow_cipher: bool,
) -> Result<PlayerInfo, TrackSourceError> {
    check_playability(&response["playabilityStatus"])?;
    let details = &response["videoDetails"];
    if details["videoId"]
        .as_str()
        .is_some_and(|got| got != id.as_str())
    {
        return Err(TrackSourceError::Unreadable(
            "el vídeo de la respuesta no es el pedido".into(),
        ));
    }
    if details["isLive"].as_bool() == Some(true) || details["isLiveContent"].as_bool() == Some(true)
    {
        return Err(TrackSourceError::Unavailable("es un directo".into()));
    }
    let seconds: u64 = details["lengthSeconds"]
        .as_str()
        .and_then(|text| text.parse().ok())
        .or_else(|| details["lengthSeconds"].as_u64())
        .filter(|seconds| *seconds > 0)
        .ok_or_else(|| TrackSourceError::Unavailable("no tiene duración conocida".into()))?;
    let title = details["title"]
        .as_str()
        .and_then(clean)
        .ok_or_else(|| TrackSourceError::Unreadable("falta el título".into()))?;
    let artist = details["author"]
        .as_str()
        .and_then(clean)
        .map(|text| artist_name(&text))
        .unwrap_or_default();
    let stream = choose_audio(&response["streamingData"]["adaptiveFormats"], allow_cipher)?;
    Ok(PlayerInfo {
        track: Track {
            thumbnail: Some(thumbnail_url(id)),
            id: id.clone(),
            title,
            artist,
            duration: Duration::from_secs(seconds),
        },
        stream,
    })
}

fn check_playability(status: &Value) -> Result<(), TrackSourceError> {
    match status["status"].as_str() {
        Some("OK") => Ok(()),
        Some("ERROR") => Err(TrackSourceError::NotFound),
        Some("LOGIN_REQUIRED") => Err(TrackSourceError::Unavailable(match reason_of(status) {
            Some(reason) => format!("YouTube exige iniciar sesión: {reason}"),
            None => "YouTube exige iniciar sesión".to_owned(),
        })),
        Some(other) => Err(TrackSourceError::Unavailable(
            reason_of(status).unwrap_or_else(|| other.to_ascii_lowercase()),
        )),
        None => Err(TrackSourceError::Unreadable(
            "falta el estado de reproducción".into(),
        )),
    }
}

/// El motivo que YouTube da de que no se pueda reproducir, de una línea y acotado.
fn reason_of(status: &Value) -> Option<String> {
    let reason = status["reason"].as_str().and_then(clean)?;
    Some(reason.chars().take(MAX_REASON_CHARS).collect())
}

/// Elige el audio AAC en MP4: el mayor bitrate que no pase del preferido o, si todos pasan, el
/// más ligero. Los formatos con `signatureCipher` solo entran con `allow_cipher` (D10).
fn choose_audio(formats: &Value, allow_cipher: bool) -> Result<AudioStream, TrackSourceError> {
    let formats = formats.as_array().map(Vec::as_slice).unwrap_or_default();
    let mut candidates: Vec<(u64, AudioStream)> = Vec::new();
    let mut ciphered = false;
    for format in formats {
        let is_aac_mp4 = format["mimeType"]
            .as_str()
            .is_some_and(|mime| mime.starts_with("audio/mp4"));
        if !is_aac_mp4 {
            continue;
        }
        let (url, cipher) = if let Some(url) = format["url"].as_str() {
            (url.to_owned(), None)
        } else {
            let text = format["signatureCipher"]
                .as_str()
                .or_else(|| format["cipher"].as_str());
            let Some(text) = text else {
                continue;
            };
            match parse_cipher(text) {
                Some((url, cipher)) if allow_cipher => (url, Some(cipher)),
                _ => {
                    ciphered = true;
                    continue;
                }
            }
        };
        let bitrate = format["bitrate"]
            .as_u64()
            .or_else(|| format["averageBitrate"].as_u64())
            .unwrap_or(0);
        let content_length = format["contentLength"]
            .as_str()
            .and_then(|text| text.parse().ok())
            .or_else(|| format["contentLength"].as_u64());
        candidates.push((
            bitrate,
            AudioStream {
                url,
                content_length,
                cipher,
            },
        ));
    }
    let within: Option<&(u64, AudioStream)> = candidates
        .iter()
        .filter(|(bitrate, _)| *bitrate <= PREFERRED_MAX_BITRATE)
        .max_by_key(|(bitrate, _)| *bitrate);
    let chosen = within.or_else(|| candidates.iter().min_by_key(|(bitrate, _)| *bitrate));
    match chosen {
        Some((_, stream)) => Ok(stream.clone()),
        None if ciphered => Err(TrackSourceError::Unavailable(
            "YouTube cifra la dirección del audio".into(),
        )),
        None => Err(TrackSourceError::Unavailable(
            "sin formato de audio compatible".into(),
        )),
    }
}

/// Separa un `signatureCipher` (`s=…&sp=…&url=…`, con cada valor codificado) en la dirección y la
/// firma por descifrar. Sin `sp`, la firma va en el parámetro `signature`.
fn parse_cipher(text: &str) -> Option<(String, Cipher)> {
    let parsed = reqwest::Url::parse(&format!("https://cipher.invalid/?{text}")).ok()?;
    let (mut url, mut signature, mut param) = (None, None, None);
    for (key, value) in parsed.query_pairs() {
        match key.as_ref() {
            "url" => url = Some(value.into_owned()),
            "s" => signature = Some(value.into_owned()),
            "sp" => param = Some(value.into_owned()),
            _ => {}
        }
    }
    let param = param
        .filter(|name| {
            !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
        .unwrap_or_else(|| "signature".to_owned());
    Some((
        url.filter(|url| !url.is_empty())?,
        Cipher {
            signature: signature.filter(|s| !s.is_empty())?,
            param,
        },
    ))
}

/// El identificador de visitante que reparte `sw.js_data`: una cadena entre comillas que empieza
/// por `Cg` (el comienzo, en base64, de su estructura interna) y sigue con base64 o su variante
/// para direcciones. La respuesta no es JSON puro, así que se busca por su forma.
pub(crate) fn parse_visitor(page: &str) -> Option<String> {
    page.match_indices("\"Cg").find_map(|(start, _)| {
        let rest = &page[start + 1..];
        let candidate = &rest[..rest.find('"')?];
        is_visitor(candidate).then(|| candidate.to_owned())
    })
}

/// El identificador de visitante que YouTube emite en una respuesta que exige iniciar sesión:
/// es con el que hay que repetir la petición, porque el que se mandó se rechazó. `None` si la
/// respuesta no exige sesión o no trae uno válido.
pub(crate) fn issued_visitor(response: &Value) -> Option<String> {
    if response["playabilityStatus"]["status"].as_str() != Some("LOGIN_REQUIRED") {
        return None;
    }
    let issued = response["responseContext"]["visitorData"].as_str()?;
    is_visitor(issued).then(|| issued.to_owned())
}

/// Un identificador de visitante tiene al menos 22 caracteres de base64 o de su variante para
/// direcciones. Lo que no cumple no se manda: acaba en una cabecera HTTP.
fn is_visitor(text: &str) -> bool {
    text.len() >= 22
        && text.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b'%' | b'_' | b'+' | b'=' | b'-')
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn el_visitante_sale_de_la_cadena_que_empieza_por_cg() {
        let page = r#")]}'
[[["Cg-corto"],["x"],"CgtAbCdEfGhIjKlMnOpQrStUvW%3D%3D","otro"]]"#;
        assert_eq!(
            parse_visitor(page).as_deref(),
            Some("CgtAbCdEfGhIjKlMnOpQrStUvW%3D%3D")
        );
        assert_eq!(parse_visitor("sin visitante"), None);
        assert_eq!(parse_visitor(r#""Cg" "CgAB cd" "Cg"#), None);
    }

    #[test]
    fn el_visitante_emitido_solo_vale_si_la_respuesta_exige_sesion() {
        let emitted = "CgtNuevoVisitante123456789";
        let login = json!({
            "playabilityStatus": { "status": "LOGIN_REQUIRED" },
            "responseContext": { "visitorData": emitted }
        });
        assert_eq!(issued_visitor(&login).as_deref(), Some(emitted));
        let ok = json!({
            "playabilityStatus": { "status": "OK" },
            "responseContext": { "visitorData": emitted }
        });
        assert_eq!(issued_visitor(&ok), None);
        let invalid = json!({
            "playabilityStatus": { "status": "LOGIN_REQUIRED" },
            "responseContext": { "visitorData": "no válido\r\n" }
        });
        assert_eq!(issued_visitor(&invalid), None);
        assert_eq!(issued_visitor(&json!({})), None);
    }

    fn id() -> VideoId {
        VideoId::parse("dQw4w9WgXcQ").unwrap()
    }

    fn renderer(id: &str, title: &str, length: Option<&str>) -> Value {
        let mut renderer = json!({
            "videoId": id,
            "title": { "runs": [{ "text": title }] },
            "ownerText": { "runs": [{ "text": "Canal" }] },
        });
        if let Some(length) = length {
            renderer["lengthText"] = json!({ "simpleText": length });
        }
        json!({ "videoRenderer": renderer })
    }

    fn search_response(items: Vec<Value>) -> Value {
        json!({ "contents": { "twoColumnSearchResultsRenderer": { "primaryContents": {
            "sectionListRenderer": { "contents": [{ "itemSectionRenderer": { "contents": items } }] }
        } } } })
    }

    #[test]
    fn el_artista_pierde_el_sufijo_topic_de_youtube() {
        assert_eq!(
            artist_name("Breaking Benjamin - Topic"),
            "Breaking Benjamin"
        );
        assert_eq!(artist_name("Canal"), "Canal");
        assert_eq!(artist_name("Los - Topic Boys"), "Los - Topic Boys");
        assert_eq!(artist_name(" - Topic"), "- Topic");
    }

    #[test]
    fn la_busqueda_toma_la_primera_pista_con_duracion_y_salta_los_directos() {
        let response = search_response(vec![
            json!({ "adSlotRenderer": {} }),
            renderer("AAAAAAAAAAA", "Directo", None),
            renderer("BBBBBBBBBBB", "Canción", Some("3:45")),
            renderer("CCCCCCCCCCC", "Otra", Some("2:00")),
        ]);
        let track = parse_search(&response).unwrap();
        assert_eq!(track.id.as_str(), "BBBBBBBBBBB");
        assert_eq!(track.title, "Canción");
        assert_eq!(track.artist, "Canal");
        assert_eq!(track.duration, Duration::from_secs(225));
        assert_eq!(
            track.thumbnail.as_deref(),
            Some("https://i.ytimg.com/vi/BBBBBBBBBBB/hqdefault.jpg")
        );
    }

    #[test]
    fn la_busqueda_sin_resultados_validos_no_devuelve_nada() {
        assert!(parse_search(&json!({})).is_none());
        assert!(
            parse_search(&search_response(vec![renderer("corto", "x", Some("1:00"))])).is_none()
        );
        assert!(
            parse_search(&search_response(vec![renderer(
                "AAAAAAAAAAA",
                "x",
                Some("0:00")
            )]))
            .is_none()
        );
        assert!(
            parse_search(&search_response(vec![renderer(
                "AAAAAAAAAAA",
                "x",
                Some("tarde")
            )]))
            .is_none()
        );
    }

    #[test]
    fn el_reloj_admite_minutos_y_horas() {
        assert_eq!(parse_clock("3:45"), Some(Duration::from_secs(225)));
        assert_eq!(parse_clock("1:02:03"), Some(Duration::from_secs(3723)));
        assert_eq!(parse_clock("45"), None);
        assert_eq!(parse_clock("1:2:3:4"), None);
        assert_eq!(parse_clock("-1:00"), None);
    }

    #[test]
    fn el_titulo_pierde_saltos_de_linea_y_se_acota() {
        let largo = "a".repeat(400);
        assert_eq!(clean("  Hola \n mundo\t"), Some("Hola mundo".to_owned()));
        assert_eq!(
            clean(&largo).map(|text| text.chars().count()),
            Some(MAX_TEXT_CHARS)
        );
        assert_eq!(clean(" \n "), None);
    }

    fn player(formats: Value) -> Value {
        json!({
            "playabilityStatus": { "status": "OK" },
            "videoDetails": {
                "videoId": "dQw4w9WgXcQ", "title": "Título", "author": "Autor",
                "lengthSeconds": "212", "isLive": false
            },
            "streamingData": { "adaptiveFormats": formats }
        })
    }

    fn aac(url: &str, bitrate: u64, length: Option<&str>) -> Value {
        let mut format = json!({
            "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"", "url": url, "bitrate": bitrate
        });
        if let Some(length) = length {
            format["contentLength"] = json!(length);
        }
        format
    }

    #[test]
    fn el_reproductor_da_la_pista_y_el_formato_aac_de_mayor_bitrate_razonable() {
        let response = player(json!([
            { "mimeType": "audio/webm; codecs=\"opus\"", "url": "https://x/webm", "bitrate": 160000 },
            { "mimeType": "video/mp4; codecs=\"avc1\"", "url": "https://x/video", "bitrate": 900000 },
            aac("https://x/bajo", 48_000, Some("100")),
            aac("https://x/medio", 128_000, Some("2048")),
            aac("https://x/alto", 256_000, Some("9999")),
        ]));
        let info = parse_player(&id(), &response, false).unwrap();
        assert_eq!(info.track.title, "Título");
        assert_eq!(info.track.duration, Duration::from_secs(212));
        assert_eq!(info.stream.url, "https://x/medio");
        assert_eq!(info.stream.content_length, Some(2048));
    }

    #[test]
    fn si_todos_los_formatos_pesan_mucho_se_toma_el_mas_ligero() {
        let response = player(json!([
            aac("https://x/a", 320_000, None),
            aac("https://x/b", 256_000, None)
        ]));
        assert_eq!(
            parse_player(&id(), &response, false).unwrap().stream.url,
            "https://x/b"
        );
    }

    #[test]
    fn un_formato_cifrado_o_la_falta_de_aac_es_un_error_claro() {
        let cifrado = player(json!([{
            "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"", "signatureCipher": "s=abc&url=x", "bitrate": 128000
        }]));
        let error = parse_player(&id(), &cifrado, false).unwrap_err();
        assert!(matches!(&error, TrackSourceError::Unavailable(text) if text.contains("cifra")));
        let solo_webm =
            player(json!([{ "mimeType": "audio/webm", "url": "https://x", "bitrate": 1 }]));
        assert!(matches!(
            parse_player(&id(), &solo_webm, false),
            Err(TrackSourceError::Unavailable(text)) if text.contains("sin formato")
        ));
    }

    #[test]
    fn los_estados_de_reproduccion_se_traducen() {
        let con_estado = |status: Value| {
            let mut response = player(json!([aac("https://x/a", 128_000, None)]));
            response["playabilityStatus"] = status;
            parse_player(&id(), &response, false)
        };
        assert_eq!(
            con_estado(json!({ "status": "ERROR" })).unwrap_err(),
            TrackSourceError::NotFound
        );
        assert_eq!(
            con_estado(json!({ "status": "LOGIN_REQUIRED" })).unwrap_err(),
            TrackSourceError::Unavailable("YouTube exige iniciar sesión".into())
        );
        assert_eq!(
            con_estado(json!({
                "status": "LOGIN_REQUIRED", "reason": "Sign in to confirm\nyou’re not a bot"
            }))
            .unwrap_err(),
            TrackSourceError::Unavailable(
                "YouTube exige iniciar sesión: Sign in to confirm you’re not a bot".into()
            )
        );
        assert!(matches!(
            con_estado(json!({ "status": "UNPLAYABLE", "reason": "Vídeo\nno disponible" })),
            Err(TrackSourceError::Unavailable(text)) if text == "Vídeo no disponible"
        ));
        assert!(matches!(
            con_estado(json!({})),
            Err(TrackSourceError::Unreadable(_))
        ));
    }

    #[test]
    fn un_directo_o_un_video_sin_duracion_o_distinto_al_pedido_se_rechaza() {
        let mut directo = player(json!([aac("https://x/a", 128_000, None)]));
        directo["videoDetails"]["isLive"] = json!(true);
        assert!(matches!(
            parse_player(&id(), &directo, false),
            Err(TrackSourceError::Unavailable(_))
        ));

        let mut sin_duracion = player(json!([aac("https://x/a", 128_000, None)]));
        sin_duracion["videoDetails"]["lengthSeconds"] = json!("0");
        assert!(matches!(
            parse_player(&id(), &sin_duracion, false),
            Err(TrackSourceError::Unavailable(_))
        ));

        let mut otro = player(json!([aac("https://x/a", 128_000, None)]));
        otro["videoDetails"]["videoId"] = json!("ZZZZZZZZZZZ");
        assert!(matches!(
            parse_player(&id(), &otro, false),
            Err(TrackSourceError::Unreadable(_))
        ));
    }

    fn ciphered(cipher: &str, bitrate: u64) -> Value {
        json!({
            "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
            "signatureCipher": cipher,
            "bitrate": bitrate,
            "contentLength": "4096"
        })
    }

    #[test]
    fn con_cifrado_permitido_un_formato_cifrado_da_su_direccion_y_su_firma() {
        let response = player(json!([ciphered(
            "s=AB%3DCD&sp=sig&url=https%3A%2F%2Frr1.googlevideo.com%2Fvideoplayback%3Fid%3D1%26n%3Dxyz",
            128_000
        )]));
        let stream = parse_player(&id(), &response, true).unwrap().stream;
        assert_eq!(
            stream.url,
            "https://rr1.googlevideo.com/videoplayback?id=1&n=xyz"
        );
        assert_eq!(
            stream.cipher,
            Some(Cipher {
                signature: "AB=CD".into(),
                param: "sig".into()
            })
        );
        assert_eq!(stream.content_length, Some(4096));
    }

    #[test]
    fn sin_el_parametro_sp_la_firma_va_en_signature() {
        let response = player(json!([ciphered("s=abc&url=https%3A%2F%2Fx%2Fv", 128_000)]));
        let stream = parse_player(&id(), &response, true).unwrap().stream;
        assert_eq!(stream.cipher.unwrap().param, "signature");
    }

    #[test]
    fn con_el_cifrado_permitido_se_prefiere_el_mejor_bitrate_razonable_sea_directo_o_cifrado() {
        let response = player(json!([
            aac("https://x/bajo", 48_000, Some("10")),
            ciphered("s=abc&sp=sig&url=https%3A%2F%2Fx%2Fmedio", 128_000),
        ]));
        let stream = parse_player(&id(), &response, true).unwrap().stream;
        assert_eq!(stream.url, "https://x/medio");
        assert!(stream.cipher.is_some());
        let directo = parse_player(&id(), &response, false).unwrap().stream;
        assert_eq!(directo.url, "https://x/bajo");
        assert!(directo.cipher.is_none());
    }

    #[test]
    fn un_cifrado_sin_firma_o_sin_direccion_no_sirve() {
        for text in ["url=https%3A%2F%2Fx%2Fv", "s=abc", "s=&url=https%3A%2F%2Fx"] {
            let response = player(json!([ciphered(text, 128_000)]));
            assert!(
                parse_player(&id(), &response, true).is_err(),
                "{text} no debería servir"
            );
        }
    }
}
