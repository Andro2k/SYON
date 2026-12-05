use crate::{
    cli::{OverlayCommand, parse_overlay, parse_rewards},
    commands::{platform_label, urls_text},
    tui::{
        UiMsg,
        state::{FeedKind, TuiState},
    },
};
use syon_app::ConnectionStatus;
use syon_engine::{Engine, load_or_create_overlay_token, overlay_urls};
use syon_storage_sqlite::SqliteRewardStore;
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
        name: "/rewards add",
        usage: "/rewards add <kick|twitch> \"<título>\" <archivo> [--volume N] [--scale N] [--pos X,Y|--random] [--duration S]",
        description: "Añade una recompensa, o sustituye entera la que ya existe, y la recarga en vivo",
        insert_text: "/rewards add ",
    },
    SlashSpec {
        name: "/rewards edit",
        usage: "/rewards edit <kick|twitch> \"<título>\" [--media <archivo>] [--rename \"<título>\"] [--volume N] [--scale N] [--pos X,Y|--random] [--duration S|--no-duration]",
        description: "Cambia solo lo indicado de una recompensa que ya existe y la recarga en vivo",
        insert_text: "/rewards edit ",
    },
    SlashSpec {
        name: "/rewards remove",
        usage: "/rewards remove <kick|twitch> \"<título>\"",
        description: "Elimina una asociación de recompensa y la recarga en vivo",
        insert_text: "/rewards remove ",
    },
    SlashSpec {
        name: "/status",
        usage: "/status",
        description: "Muestra el estado de plataformas, TTS y overlays",
        insert_text: "/status",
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
        ["/rewards", rest @ ..] => run_rewards(rest, engine, state),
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

fn run_rewards(args: &[&str], engine: &Engine, state: &mut TuiState) {
    let command = match parse_rewards(args) {
        Ok(cmd) => cmd,
        Err(error) => {
            state.push_feed(FeedKind::Error, error);
            return;
        }
    };
    let mutates = !matches!(command, crate::cli::RewardsCommand::List);
    let store = SqliteRewardStore::new(engine.paths().rewards_file());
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
                "/rewards add",
                "/rewards edit",
                "/rewards remove"
            ]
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
}
