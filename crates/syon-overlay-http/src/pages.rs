//! Páginas de overlay incrustadas en el binario. Cada una es un HTML con su JavaScript y su CSS, sin
//! herramientas de compilación ni dependencias de JavaScript; el CSS y las utilidades comunes
//! (`pages/base.css` y `pages/common.js`) se insertan en el lugar de sus marcadores al armar la tabla.
//! El chat lleva además su CSS y su JavaScript en `pages/chat.css` y `pages/chat.js`.

use std::{collections::HashMap, sync::LazyLock};

const BASE_CSS: &str = include_str!("pages/base.css");
const COMMON_JS: &str = include_str!("pages/common.js");
const CHAT_CSS: &str = include_str!("pages/chat.css");
const CHAT_JS: &str = include_str!("pages/chat.js");
const MUSIC_CSS: &str = include_str!("pages/music.css");
const MUSIC_JS: &str = include_str!("pages/music.js");

/// Páginas por ruta, sin barra inicial: `rewards`, `chat`, `music` y `widgets/<slug>`.
const SOURCES: &[(&str, &str)] = &[
    ("rewards", include_str!("pages/rewards.html")),
    ("chat", include_str!("pages/chat.html")),
    ("music", include_str!("pages/music.html")),
    (
        "widgets/shoutout",
        include_str!("pages/widgets/shoutout.html"),
    ),
    (
        "widgets/emote-combo",
        include_str!("pages/widgets/emote-combo.html"),
    ),
    ("widgets/poll", include_str!("pages/widgets/poll.html")),
    ("widgets/deaths", include_str!("pages/widgets/deaths.html")),
    ("widgets/score", include_str!("pages/widgets/score.html")),
    ("widgets/pinned", include_str!("pages/widgets/pinned.html")),
    (
        "widgets/chatters",
        include_str!("pages/widgets/chatters.html"),
    ),
    ("widgets/clock", include_str!("pages/widgets/clock.html")),
    ("widgets/timer", include_str!("pages/widgets/timer.html")),
    (
        "widgets/stopwatch",
        include_str!("pages/widgets/stopwatch.html"),
    ),
    (
        "widgets/emote-explosion",
        include_str!("pages/widgets/emote-explosion.html"),
    ),
];

static PAGES: LazyLock<HashMap<&'static str, String>> = LazyLock::new(|| {
    SOURCES
        .iter()
        .map(|(route, source)| (*route, compose(source)))
        .collect()
});

fn compose(source: &str) -> String {
    source
        .replace("/*CHAT_CSS*/", CHAT_CSS)
        .replace("/*CHAT_JS*/", CHAT_JS)
        .replace("/*MUSIC_CSS*/", MUSIC_CSS)
        .replace("/*MUSIC_JS*/", MUSIC_JS)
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
        assert!(chat.contains("O.params.get('platforms') || 'kick,twitch,youtube'"));
        assert!(chat.contains("platforms.indexOf(message.platform) < 0"));
        assert!(chat.contains("O.params.get('commands') === 'show'"));
        assert!(chat.contains("message.is_command && !showCommands"));
        assert!(chat.contains("var MAX_LINES = 100;"));
        assert!(chat.contains("while (box.childNodes.length > MAX_LINES)"));
    }

    #[test]
    fn chat_embeds_its_files_and_has_a_demo_mode() {
        let chat = page("chat");
        assert!(!chat.contains("/*CHAT_CSS*/") && !chat.contains("/*CHAT_JS*/"));
        assert!(chat.contains("O.params.get('demo') === '1'"));
        // Versiones anteriores de OBS no admiten `color-mix()`.
        assert!(!CHAT_CSS.contains("color-mix("));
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
        // La única excepción son las dos insignias globales de Twitch, de dirección fija.
        let chat = CHAT_JS.replace("'https://static-cdn.jtvnw.net/badges/v1/", "'");
        assert!(!chat.contains("https://") && !CHAT_CSS.contains("https://"));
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
        assert!(common.contains("['dark', 'light', 'minimal', 'glass']"));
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
    fn el_tema_glass_del_chat_no_depende_de_backdrop_filter() {
        // En OBS `backdrop-filter` no ve lo que hay detrás de la fuente de navegador.
        assert!(CHAT_CSS.contains(":root[data-theme=\"glass\"] .msg{"));
        assert!(!CHAT_CSS.contains("backdrop-filter"));
    }

    #[test]
    fn el_chat_usa_glass_si_la_direccion_no_pide_otro_tema() {
        assert!(CHAT_JS.contains("if (!O.params.has('theme')) document.documentElement.setAttribute('data-theme', 'glass');"));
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

    /// Cada widget con la variante de `WidgetEvent` que consume (el `widget` del mensaje JSON).
    const WIDGET_VARIANTS: &[(&str, Option<&str>)] = &[
        ("shoutout", Some("shoutout")),
        ("emote-combo", Some("emote_combo")),
        ("poll", Some("poll")),
        ("deaths", Some("deaths")),
        ("score", Some("score")),
        ("pinned", Some("pinned")),
        ("chatters", Some("chatters")),
        ("clock", None),
        ("timer", Some("timer")),
        ("stopwatch", Some("stopwatch")),
        ("emote-explosion", Some("emote_burst")),
    ];

    #[test]
    fn all_eleven_widget_routes_are_embedded() {
        use syon_app::Widget;
        assert_eq!(Widget::ALL.len(), 11);
        for widget in Widget::ALL {
            let route = format!("widgets/{}", widget.slug());
            let html = page(&route);
            assert!(html.starts_with("<!doctype html>"), "{route}");
            assert!(
                !html.contains("/*BASE_CSS*/") && !html.contains("/*COMMON_JS*/"),
                "{route}"
            );
        }
        // Ni una página de más ni una de menos: las rutas de widgets son exactamente las de `Widget`.
        let widget_routes = SOURCES
            .iter()
            .filter(|(route, _)| route.starts_with("widgets/"))
            .count();
        assert_eq!(widget_routes, Widget::ALL.len());
        assert_eq!(WIDGET_VARIANTS.len(), Widget::ALL.len());
    }

    #[test]
    fn each_widget_page_consumes_its_own_widget_variant() {
        for (slug, variant) in WIDGET_VARIANTS {
            let html = page(&format!("widgets/{slug}"));
            let call = match variant {
                Some(name) => format!("O.widget('{slug}', '{name}', function"),
                None => format!("O.widget('{slug}', null, function"),
            };
            assert!(html.contains(&call), "widgets/{slug} no declara {call}");
            // Todos usan el tema `widgets` a través del script común.
            assert!(html.contains("connect('widgets'"), "widgets/{slug}");
            assert!(
                html.contains("id=\"root\""),
                "widgets/{slug} no tiene la raíz que oculta la visibilidad"
            );
        }
    }

    #[test]
    fn widget_snapshot_restores_hidden_state() {
        // La visibilidad llega por el mismo tema que los datos y el servidor la reenvía al conectar.
        assert!(COMMON_JS.contains("if (message.widget === 'visibility')"));
        assert!(COMMON_JS.contains("message.data.widget === slug"));
        assert!(
            COMMON_JS.contains("root.classList.toggle('hidden', message.data.visible === false)")
        );
        // Un widget oculto no se vuelve visible por recibir datos: solo `visible: true` lo muestra.
        assert!(!COMMON_JS.contains("root.classList.remove('hidden')"));
        // Los mensajes de otros temas o tipos se ignoran.
        assert!(COMMON_JS.contains("if (message.type !== 'widget') return;"));
    }

    #[test]
    fn clock_theme_and_size_query_parameters_are_applied() {
        let clock = page("widgets/clock");
        assert!(clock.contains("O.params.get('hours') === '12'"));
        assert!(clock.contains("O.params.get('seconds') !== '0'"));
        assert!(clock.contains("new Date()"), "la hora la calcula la página");
        assert!(clock.contains("setInterval(render, 1000)"));
        // Tema y tamaño los aplica el script común a todas las páginas.
        assert!(
            clock.contains("query.get('theme')") && clock.contains("size >= 25 && size <= 200")
        );
        assert!(clock.contains("data-theme") && clock.contains("style.fontSize"));
    }

    #[test]
    fn widget_pages_apply_the_look_chosen_in_the_app() {
        let clock = page("widgets/clock");
        assert!(clock.contains("message.widget === 'look'"));
        assert!(clock.contains("root.setAttribute('data-wstyle', 'dark')"));
        // La dirección manda sobre el estilo y el color solo se acepta como #rrggbb.
        assert!(clock.contains("!query.has('style')"));
        assert!(clock.contains("safeColor(look.accent)"));
        assert!(clock.contains(":root[data-wstyle=\"dark\"] .clockcard"));
    }

    #[test]
    fn data_widgets_use_the_formal_card_and_pixel_art() {
        for slug in ["widgets/poll", "widgets/chatters"] {
            assert!(page(slug).contains("class=\"fcard"), "{slug}");
            assert!(
                page(slug).contains("O.params.get('style') === 'dark'"),
                "{slug}"
            );
        }
        for slug in ["widgets/score", "widgets/deaths"] {
            let page = page(slug);
            assert!(page.contains("class=\"px"), "{slug}");
            // Las cifras se dibujan con cuadrados SVG: no hace falta una fuente de píxeles.
            assert!(page.contains("O.pixelNumber("), "{slug}");
        }
        assert!(!page("widgets/deaths").contains("@font-face"));
    }

    #[test]
    fn time_widgets_use_the_ring_pill_and_the_clock_card() {
        for slug in ["widgets/timer", "widgets/stopwatch"] {
            let page = page(slug);
            assert!(page.contains("class=\"pill\""), "{slug}");
            assert!(page.contains("O.params.get('demo') === '1'"), "{slug}");
            // El anillo empieza en el centro superior del borde de la píldora.
            assert!(page.contains("M112 5H184"), "{slug}");
        }
        let timer = page("widgets/timer");
        assert!(timer.contains("pill done") && timer.contains("pill gone"));
        let clock = page("widgets/clock");
        assert!(clock.contains("O.params.get('style') === 'dark'"));
    }

    #[test]
    fn poll_shows_counts_percentages_results_and_hides_when_gone() {
        let poll = page("widgets/poll");
        assert!(poll.contains("Math.round(100 * votes / total)"));
        assert!(poll.contains("O.count(votes) + ' · ' + percent + '%'"));
        assert!(poll.contains("'Quedan ' + O.formatDuration(left)"));
        assert!(poll.contains("current.finished && best > 0 && votes === best"));
        assert!(poll.contains("timeLabel.textContent = 'Resultados'"));
        assert!(poll.contains("if (!current) { box.classList.add('hidden'); return; }"));
        assert!(poll.contains("O.numberParam('results', 1, 120, 10)"));
    }

    #[test]
    fn pinned_message_clears_on_the_removal_event() {
        let pinned = page("widgets/pinned");
        assert!(pinned.contains("if (!pinned) { box.classList.add('hidden'); return; }"));
        assert!(pinned.contains("textContent = String(pinned.text"));
    }

    #[test]
    fn clocks_are_computed_with_the_page_clock_from_absolute_instants() {
        let timer = page("widgets/timer");
        assert!(timer.contains("state.ends_at_ms - Date.now()"));
        assert!(timer.contains("state.phase === 'paused'"));
        let stopwatch = page("widgets/stopwatch");
        assert!(stopwatch.contains("Date.now() - state.started_at_ms"));
        assert!(stopwatch.contains("state.phase === 'paused'"));
    }

    #[test]
    fn message_widgets_use_the_formal_card_the_lower_third_and_the_pill() {
        let pinned = page("widgets/pinned");
        assert!(pinned.contains("class=\"fcard hidden\""));
        assert!(pinned.contains("O.params.get('style') === 'dark'"));
        let shoutout = page("widgets/shoutout");
        // La salida recorre la entrada al revés y solo se aceptan avatares por https.
        assert!(shoutout.contains("@keyframes wipe-out"));
        assert!(shoutout.contains("box.className = 'l3 out'"));
        assert!(shoutout.contains("url.indexOf('https://') === 0"));
        let combo = page("widgets/emote-combo");
        assert!(combo.contains("class=\"pill hidden\""));
        assert!(combo.contains("box.className = 'pill gone'"));
    }

    #[test]
    fn emote_explosion_is_bounded_and_only_uses_cdn_images() {
        let explosion = page("widgets/emote-explosion");
        assert!(explosion.contains("var MAX_PARTICLES = 100;"));
        assert!(explosion.contains("O.emoteSrc(emote && emote.url)"));
        assert!(explosion.contains("if (sources.length === 0) return;"));
        assert!(explosion.contains("node.parentNode.removeChild(node)"));
    }

    #[test]
    fn counters_never_print_anything_but_a_non_negative_integer() {
        assert!(COMMON_JS.contains("function count(value)"));
        assert!(COMMON_JS.contains("Math.max(0, Math.floor(value))"));
        assert!(page("widgets/deaths").contains("O.count(data && data.count)"));
        assert!(page("widgets/score").contains("O.count(data && data.wins)"));
        assert!(page("widgets/score").contains("O.count(data && data.losses)"));
    }

    #[test]
    fn music_has_four_layouts_and_a_demo_mode() {
        let music = page("music");
        assert!(!music.contains("/*MUSIC_CSS*/") && !music.contains("/*MUSIC_JS*/"));
        for layout in ["wide", "square", "compact", "bar"] {
            assert!(music.contains(&format!(".{layout}{{")), "{layout}");
        }
        assert!(music.contains("O.params.get('demo') === '1'"));
        assert!(music.contains("message.type === 'music_config'"));
        // Las portadas vienen de otros servidores: no se leen sus píxeles.
        assert!(!MUSIC_JS.contains("getImageData"));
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
