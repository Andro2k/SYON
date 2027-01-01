//! Contenido de un mensaje de chat listo para dibujar: el texto partido en trozos de texto y de emote, y la
//! dirección de la imagen de cada emote. Es lógica pura que comparten el overlay y la interfaz.

use syon_domain::{ChatEmote, Platform};

/// Longitud máxima de un identificador de emote para armar su URL.
const MAX_EMOTE_ID_LEN: usize = 64;

/// Un trozo de un mensaje de chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatSegment {
    /// Texto tal como lo escribió el autor, con sus espacios.
    Text(String),
    /// Un emote de la plataforma.
    Emote {
        /// Identificador del emote en la plataforma; con él se arma la URL de su imagen.
        id: String,
        /// Nombre del emote, para mostrarlo mientras no hay imagen.
        name: String,
    },
}

/// Parte `text` en trozos de texto y de emote según los desplazamientos de `emotes`, que son bytes UTF-8 de `text`
/// y vienen en orden de aparición.
///
/// Un emote cuyo rango no sirve (fuera del texto, vacío, que cae en mitad de un carácter o que se solapa con el
/// anterior) se ignora y su trozo queda como texto: un desplazamiento malo nunca hace perder ni cortar el mensaje. Los
/// trozos de texto conservan sus espacios, de modo que al juntar los trozos de texto y los rangos de los emotes sale
/// el mensaje entero. En Kick el rango de un emote cubre la marca `[emote:id:nombre]` completa y en Twitch solo su
/// nombre; en los dos casos el emote sustituye a ese rango.
#[must_use]
pub fn split_message(text: &str, emotes: &[ChatEmote]) -> Vec<ChatSegment> {
    let mut segments = Vec::new();
    let mut cursor = 0;
    for emote in emotes {
        let usable = cursor <= emote.start
            && emote.start < emote.end
            && text.get(emote.start..emote.end).is_some();
        if !usable {
            continue;
        }
        if let Some(before) = text
            .get(cursor..emote.start)
            .filter(|before| !before.is_empty())
        {
            segments.push(ChatSegment::Text(before.to_owned()));
        }
        segments.push(ChatSegment::Emote {
            id: emote.id.clone(),
            name: emote.text.clone(),
        });
        cursor = emote.end;
    }
    if let Some(rest) = text.get(cursor..).filter(|rest| !rest.is_empty()) {
        segments.push(ChatSegment::Text(rest.to_owned()));
    }
    segments
}

/// Un enlace dentro de una palabra del chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatLink {
    /// Byte de la palabra donde empieza el texto del enlace.
    pub start: usize,
    /// Byte de la palabra donde termina.
    pub end: usize,
    /// La dirección que se abre; siempre `http://` o `https://`.
    pub url: String,
}

/// Busca un enlace en `word`, una palabra sin espacios. Solo cuenta lo que empieza por `http://`, `https://` o
/// `www.`; la puntuación que lo rodea queda fuera. Se descarta lo que lleve usuario antes del dominio
/// (`https://twitch.tv@otro.example`), que sirve para aparentar otro destino.
#[must_use]
pub fn find_link(word: &str) -> Option<ChatLink> {
    let start = word.len()
        - word
            .trim_start_matches(['(', '[', '{', '<', '"', '\'', '¿', '¡', '«', '“'])
            .len();
    let mut text = word.get(start..)?;
    while let Some(last) = text.chars().last() {
        let closes_own = last == ')' && text.matches('(').count() >= text.matches(')').count();
        if closes_own || !".,;:!?)]}>\"'»”".contains(last) {
            break;
        }
        text = text.get(..text.len() - last.len_utf8())?;
    }
    let lower = text.to_ascii_lowercase();
    let (scheme, skip) = if lower.starts_with("https://") {
        ("", "https://".len())
    } else if lower.starts_with("http://") {
        ("", "http://".len())
    } else if lower.starts_with("www.") {
        ("https://", 0)
    } else {
        return None;
    };
    let host = lower.get(skip..)?.split(['/', '?', '#']).next()?;
    let valid = host.contains('.')
        && !host.starts_with('.')
        && !host.ends_with('.')
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-.:".contains(&b));
    if !valid || text.chars().any(char::is_control) {
        return None;
    }
    Some(ChatLink {
        start,
        end: start + text.len(),
        url: format!("{scheme}{text}"),
    })
}

/// URL de la imagen de un emote en el CDN fijo de su plataforma. Solo se arma con un identificador de letras,
/// cifras, guion y guion bajo: nada que escriba un espectador pasa a ser una URL.
#[must_use]
pub fn emote_image_url(platform: Platform, id: &str) -> Option<String> {
    let valid = !id.is_empty()
        && id.len() <= MAX_EMOTE_ID_LEN
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if !valid {
        return None;
    }
    match platform {
        Platform::Twitch => Some(format!(
            "https://static-cdn.jtvnw.net/emoticons/v2/{id}/default/dark/2.0"
        )),
        Platform::Kick => Some(format!("https://files.kick.com/emotes/{id}/fullsize")),
        // Los emojis de YouTube llegan como texto, sin identificador con el que armar una URL.
        Platform::YouTube => None,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn los_enlaces_se_reconocen_sin_la_puntuacion_que_los_rodea() {
        let url = |word: &str| super::find_link(word).map(|link| link.url);
        assert_eq!(
            url("(https://a.example/x)."),
            Some("https://a.example/x".into())
        );
        assert_eq!(url("www.a.example,"), Some("https://www.a.example".into()));
        assert_eq!(
            url("https://a.example/Rust_(juego)"),
            Some("https://a.example/Rust_(juego)".into())
        );
        for word in [
            "hola",
            "https://",
            "https://localhost",
            "file:///C:/x",
            "https://a.example@b.example",
        ] {
            assert_eq!(url(word), None, "{word}");
        }
    }

    use super::*;

    fn emote(id: &str, text: &str, start: usize, end: usize) -> ChatEmote {
        ChatEmote {
            id: id.to_owned(),
            text: text.to_owned(),
            start,
            end,
        }
    }

    fn text(value: &str) -> ChatSegment {
        ChatSegment::Text(value.to_owned())
    }

    fn emote_segment(id: &str, name: &str) -> ChatSegment {
        ChatSegment::Emote {
            id: id.to_owned(),
            name: name.to_owned(),
        }
    }

    #[test]
    fn un_mensaje_sin_emotes_es_un_solo_texto() {
        assert_eq!(split_message("hola a todos", &[]), [text("hola a todos")]);
    }

    #[test]
    fn un_mensaje_vacio_no_tiene_trozos() {
        assert!(split_message("", &[]).is_empty());
    }

    #[test]
    fn twitch_el_emote_ocupa_solo_su_nombre() {
        let message = "Kappa hola Kappa";
        let emotes = [emote("25", "Kappa", 0, 5), emote("25", "Kappa", 11, 16)];
        assert_eq!(
            split_message(message, &emotes),
            [
                emote_segment("25", "Kappa"),
                text(" hola "),
                emote_segment("25", "Kappa")
            ]
        );
    }

    #[test]
    fn kick_el_emote_sustituye_a_toda_la_marca() {
        let message = "hola [emote:37226:KEKW] adiós";
        let start = message.find('[').expect("la marca está en el mensaje");
        let end = message.find(']').expect("la marca está cerrada") + 1;
        let emotes = [emote("37226", "KEKW", start, end)];
        assert_eq!(
            split_message(message, &emotes),
            [
                text("hola "),
                emote_segment("37226", "KEKW"),
                text(" adiós")
            ]
        );
    }

    #[test]
    fn los_desplazamientos_son_bytes_y_no_caracteres() {
        let message = "ñandú Kappa 😂";
        let start = message.find("Kappa").expect("el emote está en el mensaje");
        let emotes = [emote("25", "Kappa", start, start + 5)];
        assert_eq!(
            split_message(message, &emotes),
            [text("ñandú "), emote_segment("25", "Kappa"), text(" 😂")]
        );
    }

    #[test]
    fn un_emote_pegado_a_otro_no_deja_texto_vacio() {
        let emotes = [emote("1", "A", 0, 1), emote("2", "B", 1, 2)];
        assert_eq!(
            split_message("AB", &emotes),
            [emote_segment("1", "A"), emote_segment("2", "B")]
        );
    }

    #[test]
    fn un_rango_que_corta_un_caracter_se_ignora() {
        // «ñ» ocupa los bytes 0 y 1: el rango 1..3 empieza en mitad del carácter.
        let emotes = [emote("25", "Kappa", 1, 3)];
        assert_eq!(split_message("ñandú", &emotes), [text("ñandú")]);
    }

    #[test]
    fn un_rango_fuera_del_texto_o_vacio_se_ignora() {
        let message = "hola";
        for bad in [
            emote("1", "X", 2, 99),
            emote("1", "X", 9, 12),
            emote("1", "X", 2, 2),
            emote("1", "X", 3, 1),
        ] {
            assert_eq!(split_message(message, &[bad]), [text("hola")]);
        }
    }

    #[test]
    fn un_emote_solapado_o_desordenado_se_ignora_y_el_resto_se_conserva() {
        let message = "Kappa PogChamp";
        let emotes = [
            emote("25", "Kappa", 0, 5),
            emote("9", "solapado", 3, 8),
            emote("88", "PogChamp", 6, 14),
            emote("7", "desordenado", 0, 2),
        ];
        assert_eq!(
            split_message(message, &emotes),
            [
                emote_segment("25", "Kappa"),
                text(" "),
                emote_segment("88", "PogChamp")
            ]
        );
    }

    #[test]
    fn la_url_de_twitch_y_la_de_kick_salen_de_su_cdn() {
        assert_eq!(
            emote_image_url(Platform::Twitch, "25").as_deref(),
            Some("https://static-cdn.jtvnw.net/emoticons/v2/25/default/dark/2.0")
        );
        assert_eq!(
            emote_image_url(Platform::Kick, "37226").as_deref(),
            Some("https://files.kick.com/emotes/37226/fullsize")
        );
        assert_eq!(
            emote_image_url(Platform::Twitch, "emotesv2_abc-DEF_1").as_deref(),
            Some("https://static-cdn.jtvnw.net/emoticons/v2/emotesv2_abc-DEF_1/default/dark/2.0")
        );
    }

    #[test]
    fn un_identificador_raro_no_llega_a_ser_url() {
        let largo = "a".repeat(MAX_EMOTE_ID_LEN + 1);
        for id in ["", "..", "a/b", "a b", "a?x=1", "a#b", "ñ", largo.as_str()] {
            assert_eq!(emote_image_url(Platform::Twitch, id), None, "{id:?}");
            assert_eq!(emote_image_url(Platform::Kick, id), None, "{id:?}");
        }
        let justo = "a".repeat(MAX_EMOTE_ID_LEN);
        assert!(emote_image_url(Platform::Kick, &justo).is_some());
    }
}
