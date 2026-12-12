use crate::{
    cli::{OverlayCommand, WebhooksCommand, parse_overlay, parse_rewards, parse_webhooks},
    commands::{platform_label, urls_text},
    events::sanitize,
    rewards::available_list,
    tui::{
        UiMsg,
        state::{FeedKind, TuiState},
    },
};
use std::collections::HashMap;
use syon_app::{
    CatalogError, ConnectionStatus, PlatformReward, RewardBook, RewardKey, RewardStore,
};
use syon_domain::Platform;
use syon_engine::{Engine, load_or_create_overlay_token, overlay_urls};
use syon_storage_credentials::TomlWebhookStore;
use syon_storage_sqlite::SqliteRewardStore;
use syon_webhook_reqwest::ReqwestWebhookSender;
use tokio::sync::mpsc;

/// Definición estática de un comando `/` para el menú de autocompletado y la ayuda.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlashSpec {
    /// Prefijo principal del comando (por ejemplo `"/tts"`).
    pub name: &'static str,
    /// Sintaxis completa mostrada en la ayuda y en el menú.
    pub usage: &'static str,
    /// Descripción breve en español.
    pub description: &'static str,
    /// Texto insertado al pulsar `Tab` para autocompletar.
    pub insert_text: &'static str,
}

/// Catálogo de comandos interactivos disponibles dentro de `syon run`.
pub const SLASH_SPECS: &[SlashSpec] = &[
    SlashSpec {
        name: "/help",
        usage: "/help",
        description: "Muestra todos los comandos interactivos disponibles",
        insert_text: "/help",
    },
    SlashSpec {
        name: "/tts",
        usage: "/tts <texto>",
        description: "Sintetiza y reproduce una frase en vivo",
        insert_text: "/tts ",
    },
    SlashSpec {
        name: "/tts stop",
        usage: "/tts stop",
        description: "Detiene la reproducción de voz actual y vacía la cola",
        insert_text: "/tts stop",
    },
    SlashSpec {
        name: "/overlay urls",
        usage: "/overlay urls",
        description: "Muestra las 14 direcciones de overlay con su token",
        insert_text: "/overlay urls",
    },
    SlashSpec {
        name: "/overlay token --regenerate",
        usage: "/overlay token --regenerate",
        description: "Crea un token nuevo para las páginas de overlay",
        insert_text: "/overlay token --regenerate",
    },
    SlashSpec {
        name: "/rewards list",
        usage: "/rewards list",
        description: "Lista las asociaciones de recompensas guardadas",
        insert_text: "/rewards list",
    },
    SlashSpec {
        name: "/rewards available",
        usage: "/rewards available [kick|twitch]",
        description: "Lista las recompensas de puntos que ya tiene el canal; usa #N en add, edit o remove",
        insert_text: "/rewards available ",
    },
    SlashSpec {
        name: "/rewards add",
        usage: "/rewards add <kick|twitch> \"<título>\"|#N <archivo> [--volume N] [--scale N] [--pos X,Y|--random] [--duration S]",
        description: "Añade una recompensa, o sustituye entera la que ya existe, y la recarga en vivo",
        insert_text: "/rewards add ",
    },
    SlashSpec {
        name: "/rewards edit",
        usage: "/rewards edit <kick|twitch> \"<título>\"|#N [--media <archivo>] [--rename \"<título>\"] [--volume N] [--scale N] [--pos X,Y|--random] [--duration S|--no-duration]",
        description: "Cambia solo lo indicado de una recompensa que ya existe y la recarga en vivo",
        insert_text: "/rewards edit ",
    },
    SlashSpec {
        name: "/rewards remove",
        usage: "/rewards remove <kick|twitch> \"<título>\"|#N",
        description: "Elimina una asociación de recompensa y la recarga en vivo",
        insert_text: "/rewards remove ",
    },
    SlashSpec {
        name: "/webhooks list",
        usage: "/webhooks list",
        description: "Lista los destinos de webhooks, sin dirección ni secreto",
        insert_text: "/webhooks list",
    },
    SlashSpec {
        name: "/webhooks test",
        usage: "/webhooks test <nombre|id>",
        description: "Envía un evento de prueba a un destino de webhooks",
        insert_text: "/webhooks test ",
    },
    SlashSpec {
        name: "/webhooks enable",
        usage: "/webhooks enable <nombre|id>",
        description: "Activa un destino de webhooks y lo recarga en vivo",
        insert_text: "/webhooks enable ",
    },
    SlashSpec {
        name: "/webhooks disable",
        usage: "/webhooks disable <nombre|id>",
        description: "Desactiva un destino de webhooks y lo recarga en vivo",
        insert_text: "/webhooks disable ",
    },
    SlashSpec {
        name: "/webhooks reload",
        usage: "/webhooks reload",
        description: "Relee webhooks.toml (tras `syon webhooks add` o `remove`)",
        insert_text: "/webhooks reload",
    },
    SlashSpec {
        name: "/status",
        usage: "/status",
        description: "Muestra el estado de plataformas, TTS y overlays",
        insert_text: "/status",
    },
    SlashSpec {
        name: "/reload",
        usage: "/reload",
        description: "Recarga settings.toml (comandos y filtros de chat) y recompensas sin reiniciar",
        insert_text: "/reload",
    },
    SlashSpec {
        name: "/clear",
        usage: "/clear",
        description: "Limpia los mensajes visibles del feed",
        insert_text: "/clear",
    },
    SlashSpec {
        name: "/quit",
        usage: "/quit",
        description: "Detiene las plataformas y cierra SYON",
        insert_text: "/quit",
    },
];

/// Devuelve las sugerencias cuyo nombre coincide con el prefijo escrito en `input`.
pub fn matching_commands(input: &str) -> Vec<&'static SlashSpec> {
    if !input.starts_with('/') || input.starts_with("//") {
        return Vec::new();
    }
    let query = input.trim_start().to_ascii_lowercase();
    SLASH_SPECS
        .iter()
        .filter(|spec| {
            let name = spec.name.to_ascii_lowercase();
            name.starts_with(&query) || query.starts_with(&name)
        })
        .collect()
}

/// Ejecuta un comando `/` sobre el `Engine` vivo y publica el resultado en `state`.
pub fn execute_slash(
    line: &str,
    engine: &mut Engine,
    state: &mut TuiState,
    ui_tx: &mpsc::UnboundedSender<UiMsg>,
) {
    let words = match split_shell_words(line) {
        Ok(words) => words,
        Err(error) => {
            state.push_feed(FeedKind::Error, error);
            return;
        }
    };
    let refs: Vec<&str> = words.iter().map(String::as_str).collect();
    match refs.as_slice() {
        [] => {}
        ["/help" | "/?"] => print_help(state),
        ["/clear"] => state.clear_feed(),
        ["/quit" | "/exit"] => {
            state.push_feed(FeedKind::System, "Cerrando SYON…");
            state.should_quit = true;
        }
        ["/status"] => print_status(engine, state),
        ["/reload"] => run_reload(engine, state),
        ["/tts"] => state.push_feed(FeedKind::Warning, "Uso: /tts <texto> o /tts stop"),
        ["/tts", "stop"] => match engine.tts() {
            Some(tts) => {
                tts.stop();
                state.push_feed(FeedKind::Success, "tts: reproducción detenida.");
            }
            None => state.push_feed(FeedKind::Warning, "tts: la voz no está activa."),
        },
        ["/tts", rest @ ..] => {
            let text = rest.join(" ");
            run_tts(engine, state, ui_tx, text);
        }
        ["/overlay", rest @ ..] => run_overlay(rest, engine, state),
        ["/rewards", rest @ ..] => run_rewards(rest, engine, state, ui_tx),
        ["/webhooks", rest @ ..] => run_webhooks(rest, engine, state, ui_tx),
        [other, ..] => state.push_feed(
            FeedKind::Error,
            format!("Comando desconocido: {other}. Escribe /help para ver los disponibles."),
        ),
    }
}

fn print_help(state: &mut TuiState) {
    state.push_feed(
        FeedKind::System,
        "Comandos disponibles (escribe / para ver el menú, Tab para autocompletar):",
    );
    for spec in SLASH_SPECS {
        state.push_feed(
            FeedKind::System,
            format!("  {} — {}", spec.usage, spec.description),
        );
    }
    state.push_feed(
        FeedKind::System,
        "  Mensaje normal (@kick / @twitch al inicio): envía texto al chat. //texto envía /texto.",
    );
}

fn run_reload(engine: &mut Engine, state: &mut TuiState) {
    match engine.reload_settings() {
        Ok(warnings) => {
            state.push_feed(
                FeedKind::Success,
                "reload: settings.toml y recompensas recargados.",
            );
            for warning in warnings {
                state.push_feed(FeedKind::Warning, format!("reload: {warning}"));
            }
        }
        Err(error) => {
            state.push_feed(
                FeedKind::Error,
                format!("reload: no se pudo recargar settings.toml ({error}). Se mantiene la configuración activa."),
            );
        }
    }
}

fn print_status(engine: &Engine, state: &mut TuiState) {
    let statuses = engine.connection_status();
    if statuses.is_empty() {
        state.push_feed(FeedKind::System, "Plataformas: ninguna activa.");
    } else {
        for (platform, status) in statuses {
            let label = platform_label(platform);
            let status_text = match status {
                ConnectionStatus::Disconnected => "desconectada",
                ConnectionStatus::Connecting => "conectando",
                ConnectionStatus::Connected => "conectada",
                ConnectionStatus::Reconnecting { .. } => "reconectando",
            };
            state.push_feed(FeedKind::System, format!("{label}: {status_text}"));
        }
    }
    match engine.tts() {
        Some(tts) => state.push_feed(
            FeedKind::System,
            format!("TTS: activo (en cola: {}).", tts.queued()),
        ),
        None if engine.settings().tts.enabled => {
            state.push_feed(FeedKind::Warning, "TTS: habilitado pero no disponible.");
        }
        None => state.push_feed(FeedKind::System, "TTS: deshabilitado en settings.toml."),
    }
    match engine.overlay_addr() {
        Some(addr) => state.push_feed(
            FeedKind::System,
            format!(
                "Overlays: http://{addr} (clientes WebSocket: {}).",
                engine.overlay_connections()
            ),
        ),
        None if engine.settings().overlay.enabled => {
            state.push_feed(FeedKind::Warning, "Overlays: no arrancaron.");
        }
        None => state.push_feed(FeedKind::System, "Overlays: deshabilitados."),
    }
}

fn run_tts(
    engine: &mut Engine,
    state: &mut TuiState,
    ui_tx: &mpsc::UnboundedSender<UiMsg>,
    text: String,
) {
    let Some(tts) = engine.tts().or_else(|| engine.start_tts()) else {
        state.push_feed(
            FeedKind::Error,
            "tts: no se pudo iniciar la voz (revisa el modelo o settings.toml).",
        );
        return;
    };
    state.push_feed(FeedKind::System, format!("tts: sintetizando \"{text}\"…"));
    let tx = ui_tx.clone();
    engine.runtime_handle().spawn(async move {
        let msg = match tts.speak_and_wait(&text).await {
            Ok(()) => UiMsg::Line {
                kind: FeedKind::Success,
                text: "tts: frase reproducida.".to_owned(),
            },
            Err(error) => UiMsg::Line {
                kind: FeedKind::Error,
                text: format!("tts: no se pudo reproducir: {error}"),
            },
        };
        let _ = tx.send(msg);
    });
}

fn run_overlay(args: &[&str], engine: &Engine, state: &mut TuiState) {
    let command = match parse_overlay(args) {
        Ok(cmd) => cmd,
        Err(error) => {
            state.push_feed(FeedKind::Error, error);
            return;
        }
    };
    match command {
        OverlayCommand::Urls => match overlay_urls(engine.paths()) {
            Ok(urls) => {
                if !urls.enabled {
                    state.push_feed(
                        FeedKind::Warning,
                        "Aviso: [overlay] enabled es falso en settings.toml.",
                    );
                }
                state.push_feed(FeedKind::System, urls_text(&urls));
            }
            Err(error) => state.push_feed(FeedKind::Error, error.to_string()),
        },
        OverlayCommand::RegenerateToken => match load_or_create_overlay_token(engine.paths(), true)
        {
            Ok(_) => state.push_feed(
                FeedKind::Success,
                "Token nuevo creado. Usa /overlay urls para ver las direcciones; reinicia `syon run` para aplicarlo al servidor en marcha.",
            ),
            Err(error) => state.push_feed(FeedKind::Error, error.to_string()),
        },
    }
}

/// `/rewards available [kick|twitch]`: pide a cada plataforma sus recompensas de puntos. La respuesta llega
/// después como `UiMsg::PlatformRewards`.
fn run_available(
    args: &[&str],
    engine: &Engine,
    state: &mut TuiState,
    ui_tx: &mpsc::UnboundedSender<UiMsg>,
) {
    let platforms = match args {
        [] => engine.chat_platforms(),
        [name] => match platform_from_name(name) {
            Some(platform) => vec![platform],
            None => {
                state.push_feed(
                    FeedKind::Error,
                    format!(
                        "plataforma desconocida: {} (usa kick o twitch)",
                        sanitize(name)
                    ),
                );
                return;
            }
        },
        _ => {
            state.push_feed(FeedKind::Warning, "Uso: /rewards available [kick|twitch]");
            return;
        }
    };
    if platforms.is_empty() {
        state.push_feed(
            FeedKind::Warning,
            "No hay ninguna plataforma con sesión iniciada: no hay recompensas que consultar.",
        );
        return;
    }
    for platform in platforms {
        state.push_feed(
            FeedKind::System,
            format!(
                "Consultando las recompensas de {}…",
                platform_label(platform)
            ),
        );
        let tx = ui_tx.clone();
        engine.list_platform_rewards(platform, move |result| {
            let _ = tx.send(UiMsg::PlatformRewards { platform, result });
        });
    }
}

/// Recibe la respuesta de una plataforma: guarda la lista para los `#N` y la muestra, marcando las que ya
/// tienen una asociación.
pub fn show_platform_rewards(
    engine: &Engine,
    state: &mut TuiState,
    platform: Platform,
    result: Result<Vec<PlatformReward>, CatalogError>,
) {
    let rewards = match result {
        Ok(rewards) => rewards,
        Err(error) => {
            let kind = match error {
                CatalogError::Failed(_) => FeedKind::Error,
                CatalogError::NotAvailable | CatalogError::MissingPermission(_) => {
                    FeedKind::Warning
                }
            };
            state.push_feed(
                kind,
                format!(
                    "{}: {}",
                    platform_label(platform),
                    sanitize(&error.to_string())
                ),
            );
            return;
        }
    };
    let store = SqliteRewardStore::new(engine.paths().database_file());
    let (book, _) =
        RewardBook::from_mappings(store.load().map(|load| load.mappings).unwrap_or_default());
    let text = available_text(platform, &rewards, |title| {
        let key = RewardKey::new(platform, title).ok()?;
        let mapping = book.find(&key)?;
        mapping
            .media()
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
    });
    state.reward_lists.insert(platform, rewards);
    state.push_feed(FeedKind::System, text);
}

/// Texto de `/rewards available` para una plataforma: la lista numerada (la misma de `syon rewards available`) y,
/// si hay recompensas, cómo usar `#N` en lugar del título.
fn available_text(
    platform: Platform,
    rewards: &[PlatformReward],
    mapped: impl Fn(&str) -> Option<String>,
) -> String {
    let mut text = available_list(platform, rewards, mapped);
    if !rewards.is_empty() {
        let name = platform_label(platform).to_ascii_lowercase();
        text.push_str(&format!(
            "\n  Usa #N en lugar del título: /rewards add {name} #1 <archivo> · /rewards edit {name} #1 --volume 0.5"
        ));
    }
    text
}

fn platform_from_name(name: &str) -> Option<Platform> {
    match name.to_ascii_lowercase().as_str() {
        "kick" => Some(Platform::Kick),
        "twitch" => Some(Platform::Twitch),
        _ => None,
    }
}

/// `#N` como `N`: un número entero positivo tras la almohadilla y nada más.
fn pick_number(word: &str) -> Option<usize> {
    let digits = word.strip_prefix('#')?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    // Solo hay cifras: si no cabe en un `usize` es una posición enorme, que no está en la lista.
    Some(digits.parse().unwrap_or(usize::MAX))
}

/// Si el título de `add`, `edit` o `remove` es `#N`, lo sustituye por el título de esa recompensa en la última
/// lista de `/rewards available` de la plataforma. Devuelve las palabras ya resueltas y el título elegido, o
/// `None` si el comando no usa `#N`.
fn resolve_pick(
    args: &[&str],
    lists: &HashMap<Platform, Vec<PlatformReward>>,
) -> Result<Option<(Vec<String>, String)>, String> {
    let ["add" | "edit" | "remove", platform_word, pick, ..] = args else {
        return Ok(None);
    };
    let Some(number) = pick_number(pick) else {
        return Ok(None);
    };
    let Some(platform) = platform_from_name(platform_word) else {
        // La plataforma mal escrita la reporta el análisis normal del comando.
        return Ok(None);
    };
    let name = platform_label(platform);
    let list = lists.get(&platform).ok_or_else(|| {
        format!(
            "{pick}: primero pide la lista con /rewards available {}",
            platform_word.to_ascii_lowercase()
        )
    })?;
    let reward = number
        .checked_sub(1)
        .and_then(|index| list.get(index))
        .ok_or_else(|| {
            format!(
                "{pick}: la última lista de {name} tiene {} recompensas",
                list.len()
            )
        })?;
    let mut words: Vec<String> = args.iter().map(|word| (*word).to_owned()).collect();
    words[2] = reward.title.clone();
    Ok(Some((words, reward.title.clone())))
}

fn run_rewards(
    args: &[&str],
    engine: &Engine,
    state: &mut TuiState,
    ui_tx: &mpsc::UnboundedSender<UiMsg>,
) {
    if let ["available", rest @ ..] = args {
        run_available(rest, engine, state, ui_tx);
        return;
    }
    let resolved = match resolve_pick(args, &state.reward_lists) {
        Ok(resolved) => resolved,
        Err(error) => {
            state.push_feed(FeedKind::Error, error);
            return;
        }
    };
    let words;
    let args = match resolved {
        Some((resolved_words, title)) => {
            state.push_feed(
                FeedKind::System,
                format!("{} = «{}»", args[2], sanitize(&title)),
            );
            words = resolved_words;
            words.iter().map(String::as_str).collect::<Vec<_>>()
        }
        None => args.to_vec(),
    };
    let args = args.as_slice();
    let command = match parse_rewards(args) {
        Ok(cmd) => cmd,
        Err(error) => {
            state.push_feed(FeedKind::Error, error);
            return;
        }
    };
    let mutates = !matches!(command, crate::cli::RewardsCommand::List);
    let store = SqliteRewardStore::new(engine.paths().database_file());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let ok = crate::rewards::execute(&store, command, &mut out, &mut err);
    if !out.is_empty() {
        let text = String::from_utf8_lossy(&out).trim_end().to_owned();
        if !text.is_empty() {
            state.push_feed(FeedKind::System, text);
        }
    }
    if !err.is_empty() {
        let text = String::from_utf8_lossy(&err).trim_end().to_owned();
        if !text.is_empty() {
            state.push_feed(FeedKind::Error, text);
        }
    }
    if ok && mutates {
        engine.reload_rewards();
        state.push_feed(
            FeedKind::Success,
            "rewards: asociaciones recargadas en el engine vivo.",
        );
    }
}

/// `/webhooks list|test|enable|disable|reload`. Añadir y quitar destinos solo se hace con
/// `syon webhooks add|remove` en la terminal, para que la dirección no pase por el feed ni por el
/// historial de la TUI (diseño 014, D7).
fn run_webhooks(
    args: &[&str],
    engine: &Engine,
    state: &mut TuiState,
    ui_tx: &mpsc::UnboundedSender<UiMsg>,
) {
    match args {
        ["reload"] => {
            match engine.reload_webhooks() {
                Ok(active) => state.push_feed(
                    FeedKind::Success,
                    format!("webhooks: destinos recargados ({active} activos)."),
                ),
                Err(error) => state.push_feed(FeedKind::Error, format!("webhooks: {error}")),
            }
            return;
        }
        ["add" | "remove", ..] => {
            state.push_feed(
                FeedKind::Warning,
                "webhooks: añadir y quitar destinos se hace en la terminal con `syon webhooks add` o `remove` (la dirección no debe pasar por aquí); después escribe /webhooks reload.",
            );
            return;
        }
        _ => {}
    }
    let command = match parse_webhooks(args) {
        Ok(command) => command,
        Err(error) => {
            state.push_feed(FeedKind::Error, error);
            return;
        }
    };
    let store = TomlWebhookStore::new(engine.paths().webhooks_file());
    if let WebhooksCommand::Test { target } = &command {
        spawn_webhook_test(&store, target, engine, state, ui_tx);
        return;
    }
    let sender = match ReqwestWebhookSender::new() {
        Ok(sender) => sender,
        Err(error) => {
            state.push_feed(
                FeedKind::Error,
                format!("webhooks: no se pudo crear el cliente HTTP: {error}"),
            );
            return;
        }
    };
    let mutates = !matches!(command, WebhooksCommand::List);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let ok = crate::webhooks::execute(
        &store,
        &sender,
        command,
        &mut std::io::empty(),
        &mut out,
        &mut err,
    );
    push_output(state, FeedKind::System, &out);
    push_output(state, FeedKind::Error, &err);
    if ok && mutates {
        match engine.reload_webhooks() {
            Ok(active) => state.push_feed(
                FeedKind::Success,
                format!("webhooks: destinos recargados en el engine vivo ({active} activos)."),
            ),
            Err(error) => state.push_feed(FeedKind::Error, format!("webhooks: {error}")),
        }
    }
}

fn push_output(state: &mut TuiState, kind: FeedKind, bytes: &[u8]) {
    let text = String::from_utf8_lossy(bytes).trim_end().to_owned();
    if !text.is_empty() {
        state.push_feed(kind, text);
    }
}

/// Lanza el envío de prueba en el runtime del engine para no bloquear la interfaz.
fn spawn_webhook_test(
    store: &TomlWebhookStore,
    target: &str,
    engine: &Engine,
    state: &mut TuiState,
    ui_tx: &mpsc::UnboundedSender<UiMsg>,
) {
    let mut err = Vec::new();
    let Some(endpoint) = crate::webhooks::locate(store, target, &mut err) else {
        push_output(state, FeedKind::Error, &err);
        return;
    };
    let sender = match ReqwestWebhookSender::new() {
        Ok(sender) => sender,
        Err(error) => {
            state.push_feed(
                FeedKind::Error,
                format!("webhooks: no se pudo crear el cliente HTTP: {error}"),
            );
            return;
        }
    };
    state.push_feed(FeedKind::System, "webhooks: enviando la prueba…");
    let tx = ui_tx.clone();
    engine.runtime_handle().spawn(async move {
        let report = crate::webhooks::send_test(&sender, &endpoint).await;
        let kind = if report.ok {
            FeedKind::Success
        } else {
            FeedKind::Error
        };
        let _ = tx.send(UiMsg::Line {
            kind,
            text: report.line,
        });
    });
}

/// Divide una línea respetando comillas dobles o simples para argumentos como títulos con espacios.
pub fn split_shell_words(input: &str) -> Result<Vec<String>, String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut in_token = false;
    let mut quote: Option<char> = None;
    let mut escape = false;

    for ch in input.chars() {
        if escape {
            current.push(ch);
            escape = false;
            in_token = true;
            continue;
        }
        if let Some(q) = quote {
            if ch == '\\' && q == '"' {
                escape = true;
            } else if ch == q {
                quote = None;
            } else {
                current.push(ch);
            }
            continue;
        }
        match ch {
            '"' | '\'' => {
                quote = Some(ch);
                in_token = true;
            }
            c if c.is_whitespace() => {
                if in_token {
                    words.push(std::mem::take(&mut current));
                    in_token = false;
                }
            }
            c => {
                current.push(c);
                in_token = true;
            }
        }
    }

    if escape || quote.is_some() {
        return Err("Comillas sin cerrar en el comando.".to_owned());
    }
    if in_token {
        words.push(current);
    }
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filtra_comandos_slash_por_prefijo() {
        let all = matching_commands("/");
        assert_eq!(all.len(), SLASH_SPECS.len());

        let tts: Vec<_> = matching_commands("/t").iter().map(|s| s.name).collect();
        assert_eq!(tts, vec!["/tts", "/tts stop"]);

        let rewards: Vec<_> = matching_commands("/rew").iter().map(|s| s.name).collect();
        assert_eq!(
            rewards,
            vec![
                "/rewards list",
                "/rewards available",
                "/rewards add",
                "/rewards edit",
                "/rewards remove"
            ]
        );

        let webhooks: Vec<_> = matching_commands("/web").iter().map(|s| s.name).collect();
        assert_eq!(
            webhooks,
            vec![
                "/webhooks list",
                "/webhooks test",
                "/webhooks enable",
                "/webhooks disable",
                "/webhooks reload"
            ]
        );
        assert!(
            webhooks
                .iter()
                .all(|name| !name.contains("add") && !name.contains("remove"))
        );

        assert!(matching_commands("hola").is_empty());
        assert!(matching_commands("//hola").is_empty());
    }

    #[test]
    fn divide_palabras_con_comillas() {
        let words =
            split_shell_words(r#"/rewards add kick "Alerta épica" media/alerta.png --volume 0.5"#)
                .unwrap();
        assert_eq!(
            words,
            vec![
                "/rewards",
                "add",
                "kick",
                "Alerta épica",
                "media/alerta.png",
                "--volume",
                "0.5",
            ]
        );
    }

    #[test]
    fn rechaza_comillas_sin_cerrar() {
        assert!(split_shell_words("/rewards add kick \"sin cerrar").is_err());
    }

    fn reward(id: &str, title: &str, cost: Option<u64>, enabled: bool) -> PlatformReward {
        PlatformReward {
            id: id.to_owned(),
            title: title.to_owned(),
            cost,
            enabled,
            description: String::new(),
            color: String::new(),
            requires_input: false,
            editable: true,
        }
    }

    fn lists() -> HashMap<Platform, Vec<PlatformReward>> {
        HashMap::from([(
            Platform::Kick,
            vec![
                reward("1", "Agua", Some(100), true),
                reward("2", "Baile épico", Some(500), true),
            ],
        )])
    }

    #[test]
    fn hash_n_se_sustituye_por_el_titulo_de_la_ultima_lista() {
        let args = ["add", "kick", "#2", "media/b.mp4", "--volume", "0.5"];
        let (words, title) = resolve_pick(&args, &lists()).unwrap().unwrap();
        assert_eq!(title, "Baile épico");
        assert_eq!(
            words,
            [
                "add",
                "kick",
                "Baile épico",
                "media/b.mp4",
                "--volume",
                "0.5"
            ]
        );
        // La plataforma se reconoce sin distinguir mayúsculas, y vale para edit y remove.
        let edit = ["edit", "KICK", "#1", "--scale", "2"];
        assert!(resolve_pick(&edit, &lists()).unwrap().is_some());
        let remove = ["remove", "kick", "#1"];
        assert!(resolve_pick(&remove, &lists()).unwrap().is_some());
    }

    #[test]
    fn lo_que_no_es_un_hash_n_valido_no_se_toca() {
        let lists = lists();
        for args in [
            vec!["add", "kick", "Baile", "a.png"],
            vec!["add", "kick", "#", "a.png"],
            vec!["add", "kick", "#x", "a.png"],
            vec!["add", "kick", "#1x", "a.png"],
            vec!["add", "kick", "#-1", "a.png"],
            vec!["list"],
            vec!["add", "kick"],
            vec!["add", "youtube", "#1", "a.png"],
        ] {
            assert_eq!(resolve_pick(&args, &lists), Ok(None), "{args:?}");
        }
        // Un `#N` en otra posición (el archivo) es un nombre de archivo, no una referencia.
        assert_eq!(
            resolve_pick(&["add", "kick", "Baile", "#2"], &lists),
            Ok(None)
        );
    }

    #[test]
    fn hash_n_sin_lista_o_fuera_de_rango_explica_que_hacer() {
        let error = resolve_pick(&["add", "twitch", "#1", "a.png"], &lists()).unwrap_err();
        assert!(error.contains("/rewards available twitch"), "{error}");
        for pick in ["#0", "#3", "#99999999999999999999"] {
            let error = resolve_pick(&["add", "kick", pick, "a.png"], &lists()).unwrap_err();
            assert!(error.contains("tiene 2 recompensas"), "{pick}: {error}");
        }
    }

    #[test]
    fn la_lista_numera_marca_las_asociadas_y_limpia_los_titulos() {
        let rewards = vec![
            reward("1", "Agua", Some(100), true),
            reward("2", "Baile\u{1b}[31m", None, false),
        ];
        let text = available_text(Platform::Kick, &rewards, |title| {
            (title == "Agua").then(|| "agua.mp4".to_owned())
        });
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "Recompensas de Kick (2):");
        assert_eq!(lines[1], "  #1  Agua — 100 puntos  ✓ asociada: agua.mp4");
        assert!(
            lines[2].starts_with("  #2  Baile") && lines[2].ends_with("(desactivada)"),
            "{}",
            lines[2]
        );
        assert!(!text.contains('\u{1b}'), "sin caracteres de control");
        assert!(lines[3].contains("/rewards add kick #1"), "{}", lines[3]);
    }

    #[test]
    fn un_canal_sin_recompensas_lo_dice() {
        let text = available_text(Platform::Twitch, &[], |_| None);
        assert!(text.contains("no tiene recompensas"), "{text}");
        assert!(!text.contains("#1"));
    }

    #[test]
    fn el_menu_y_la_ayuda_incluyen_available_y_la_referencia_hash_n() {
        let spec = SLASH_SPECS
            .iter()
            .find(|spec| spec.name == "/rewards available")
            .unwrap();
        assert!(spec.usage.contains("[kick|twitch]"));
        assert_eq!(spec.insert_text, "/rewards available ");
        for name in ["/rewards add", "/rewards edit", "/rewards remove"] {
            let spec = SLASH_SPECS.iter().find(|spec| spec.name == name).unwrap();
            assert!(spec.usage.contains("|#N"), "{name}: {}", spec.usage);
        }
    }
}
