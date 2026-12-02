//! Páginas de overlay incrustadas en el binario. Cada una es un HTML con su JavaScript y su CSS, sin
//! herramientas de compilación ni dependencias de JavaScript; el CSS y las utilidades comunes
//! (`pages/base.css` y `pages/common.js`) se insertan en el lugar de sus marcadores al armar la tabla.

use std::{collections::HashMap, sync::LazyLock};

const BASE_CSS: &str = include_str!("pages/base.css");
const COMMON_JS: &str = include_str!("pages/common.js");

/// Páginas por ruta, sin barra inicial: `rewards`, `chat`, `music` y `widgets/<slug>`.
const SOURCES: &[(&str, &str)] = &[
    ("rewards", include_str!("pages/rewards.html")),
    ("chat", include_str!("pages/chat.html")),
    ("music", include_str!("pages/music.html")),
];

static PAGES: LazyLock<HashMap<&'static str, String>> = LazyLock::new(|| {
    SOURCES
        .iter()
        .map(|(route, source)| (*route, compose(source)))
        .collect()
});

fn compose(source: &str) -> String {
    source
        .replace("/*BASE_CSS*/", BASE_CSS)
        .replace("/*COMMON_JS*/", COMMON_JS)
}

/// Texto de la página de una ruta (`rewards`, `chat`, `music` o `widgets/<slug>`), si existe.
pub(crate) fn lookup(route: &str) -> Option<&'static str> {
    PAGES.get(route).map(String::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Construcciones que interpretarían como HTML o como código algo que escribe un espectador.
    const FORBIDDEN: &[&str] = &[
        "innerHTML",
        "outerHTML",
        "insertAdjacentHTML",
        "document.write",
        "eval(",
        "new Function",
        "setTimeout(\"",
        "setInterval(\"",
    ];

    fn page(route: &str) -> &'static str {
        lookup(route).unwrap_or_else(|| panic!("falta la página {route}"))
    }

    #[test]
    fn each_page_uses_its_topic_and_handles_snapshot() {
        for (route, topic, message_type) in [
            ("rewards", "rewards", "reward"),
            ("chat", "chat", "chat"),
            ("music", "music", "music"),
        ] {
            let html = page(route);
            assert!(
                html.contains(&format!("O.connect('{topic}'")),
                "{route}: no se conecta a su tema"
            );
            assert!(
                html.contains(&format!("'{message_type}'")),
                "{route}: no filtra su tipo de mensaje"
            );
            // El token y el reintento vienen del script común, que ya está dentro.
            assert!(
                html.contains("new URLSearchParams(location.search)"),
                "{route}"
            );
            assert!(html.contains("query.get('token')"), "{route}");
            assert!(html.contains("socket.onclose"), "{route}: no reconecta");
            // Ningún marcador sin sustituir.
            assert!(
                !html.contains("/*BASE_CSS*/") && !html.contains("/*COMMON_JS*/"),
                "{route}"
            );
            assert!(html.starts_with("<!doctype html>"), "{route}");
        }
        // La música pinta el estado vacío y el estado inicial con el mismo camino: `show(null)` la oculta.
        let music = page("music");
        assert!(music.contains("if (!playing)"));
        assert!(music.contains("now.classList.add('hidden')"));
        assert!(
            music.contains("receivedAt"),
            "la barra debe avanzar con el reloj de la página"
        );
    }

    #[test]
    fn unknown_routes_have_no_page() {
        for route in [
            "", "overlay", "shoutout", "widgets", "Chat", "chat/", "/chat",
        ] {
            assert!(lookup(route).is_none(), "{route:?}");
        }
    }

    #[test]
    fn chat_filters_platforms_and_hides_commands() {
        let chat = page("chat");
        assert!(chat.contains("O.params.get('platforms') || 'kick,twitch'"));
        assert!(chat.contains("platforms.indexOf(message.platform) < 0"));
        assert!(chat.contains("O.params.get('commands') === 'show'"));
        assert!(chat.contains("message.is_command && !showCommands"));
        assert!(chat.contains("var MAX_LINES = 100;"));
        assert!(chat.contains("while (box.childNodes.length > MAX_LINES)"));
    }

    #[test]
    fn reward_queue_is_capped_at_fifty() {
        let rewards = page("rewards");
        assert!(rewards.contains("var MAX_QUEUE = 50;"));
        assert!(rewards.contains("while (queue.length > MAX_QUEUE) queue.shift();"));
        // Una a la vez.
        assert!(rewards.contains("if (busy || queue.length === 0) return;"));
        assert!(rewards.contains("var DEFAULT_IMAGE_MS = 5000;"));
    }

    #[test]
    fn reward_media_completion_and_watchdogs_are_wired() {
        let rewards = page("rewards");
        // Imagen: termina por duración; vídeo y audio, al acabar.
        assert!(rewards.contains("clamp(alert.duration_ms, 100, MAX_PLAY_MS, DEFAULT_IMAGE_MS)"));
        assert!(rewards.contains("node.onended = finish;"));
        // Errores y `play()` rechazado no bloquean la cola.
        assert!(rewards.contains("node.onerror = finish;"));
        assert!(rewards.contains("started.catch(finish)"));
        // Vigilantes: de arranque y de duración máxima.
        assert!(rewards.contains("var START_TIMEOUT_MS = 10000;"));
        assert!(rewards.contains("var MAX_PLAY_MS = 10 * 60 * 1000;"));
        assert!(rewards.contains("after(MAX_PLAY_MS)"));
        assert!(rewards.contains("clearTimeout(loadWatch)"));
        // Solo se reproducen medios del servidor y de un tipo conocido.
        assert!(rewards.contains("O.mediaUrl(alert.media)"));
        assert!(page("rewards").contains("indexOf('/media/') !== 0"));
        // La alerta termina una sola vez.
        assert!(rewards.contains("if (finished) return;"));
    }

    #[test]
    fn emote_images_only_come_from_the_fixed_cdn_hosts() {
        let common = COMMON_JS;
        assert!(common.contains("'https://static-cdn.jtvnw.net/'"));
        assert!(common.contains("'https://files.kick.com/'"));
        assert!(common.contains("function emoteSrc(url)"));
        // El chat usa ese filtro y no arma URL por su cuenta.
        assert!(page("chat").contains("O.renderMessage(message.text, message.emotes)"));
        let chat_source = SOURCES
            .iter()
            .find(|(route, _)| *route == "chat")
            .unwrap()
            .1;
        assert!(
            !chat_source.contains("https://"),
            "la página de chat no arma URL por su cuenta"
        );
        // Los desplazamientos son bytes UTF-8.
        assert!(common.contains("new TextEncoder()") && common.contains("bytes.subarray"));
    }

    #[test]
    fn colors_are_validated_before_reaching_a_style() {
        assert!(COMMON_JS.contains("/^#[0-9a-fA-F]{6}$/"));
        assert!(page("chat").contains("O.safeColor(message.color)"));
    }

    #[test]
    fn query_parameters_control_theme_size_and_token() {
        let common = COMMON_JS;
        assert!(common.contains("query.get('theme')"));
        assert!(common.contains("['dark', 'light', 'minimal']"));
        assert!(common.contains("size >= 25 && size <= 200"));
        assert!(common.contains("data-theme"));
        assert!(common.contains("'&token=' + encodeURIComponent(token)"));
        assert!(common.contains("path + '?token=' + encodeURIComponent(token)"));
        for theme in ["dark", "light", "minimal"] {
            assert!(
                BASE_CSS.contains(&format!("data-theme=\"{theme}\"")) || theme == "dark",
                "{theme}"
            );
        }
    }

    #[test]
    fn page_sources_never_use_inner_html() {
        let mut checked = 0;
        for (route, source) in SOURCES {
            for text in [*source, &compose(source)] {
                for forbidden in FORBIDDEN {
                    assert!(!text.contains(forbidden), "{route} usa {forbidden}");
                }
            }
            checked += 1;
        }
        for forbidden in FORBIDDEN {
            assert!(!COMMON_JS.contains(forbidden), "common.js usa {forbidden}");
            assert!(!BASE_CSS.contains(forbidden), "base.css usa {forbidden}");
        }
        assert_eq!(checked, SOURCES.len());
    }

    #[test]
    fn pages_do_not_load_anything_from_outside() {
        for (route, _) in SOURCES {
            let html = page(route);
            for outside in ["<script src", "<link ", "@import", "url(http", "<iframe"] {
                assert!(
                    !html.contains(outside),
                    "{route} carga algo externo: {outside}"
                );
            }
        }
    }

    #[test]
    fn music_only_accepts_https_or_data_thumbnails() {
        let music = page("music");
        assert!(
            music.contains("url.indexOf('https://') === 0 || url.indexOf('data:image/') === 0")
        );
        assert!(music.contains("title.textContent"));
        assert!(music.contains("artist.textContent"));
    }
}
