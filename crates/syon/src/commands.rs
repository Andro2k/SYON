//! Los comandos `run`, `login`, `tts`, `music`, `rewards` y `overlay`. Devuelven el código de salida del proceso.

use crate::{
    chat_input,
    cli::{MusicCommand, OverlayCommand, RewardsCommand},
    credentials, events,
};
use std::{
    io::{self, Write},
    process::ExitCode,
};
use syon_domain::Platform;
use syon_engine::{
    AppPaths, Engine, LoginOutcome, OverlayUrls, PlatformStartError, PlatformStartWarning,
    load_or_create_overlay_token, overlay_urls,
};
use syon_storage_sqlite::SqliteRewardStore;

/// Versión que se muestra y que recibe el engine.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Capacidad de la cola del consumidor de la consola dentro del bus.
pub(crate) const CONSOLE_QUEUE: usize = 1024;

fn failure() -> ExitCode {
    ExitCode::from(1)
}

/// Arranca el engine. Un fallo se dice por `stderr`, porque puede no haber registro todavía.
fn start_engine() -> Result<Engine, ExitCode> {
    let paths = AppPaths::from_system().map_err(|error| {
        eprintln!("No se pudieron resolver las carpetas de SYON: {error}");
        failure()
    })?;
    Engine::start(paths, VERSION).map_err(|error| {
        eprintln!("No se pudo arrancar SYON: {error}");
        failure()
    })
}

pub(crate) fn platform_label(platform: Platform) -> &'static str {
    match platform {
        Platform::Kick => "Kick",
        Platform::Twitch => "Twitch",
    }
}

/// Línea de aviso de una plataforma que arrancó con una limitación. El engine no sabe de variables
/// de entorno: el detalle de cómo definir las credenciales lo añade el binario, si lo hay.
pub(crate) fn warning_line(
    name: &str,
    warning: &PlatformStartWarning,
    missing: Option<&credentials::Missing>,
) -> String {
    match missing {
        Some(missing) => format!("{name}: aviso: {warning}. Detalle: {missing}."),
        None => format!("{name}: aviso: {warning}."),
    }
}

/// `syon` / `syon run`: conecta las plataformas activadas, abre la TUI si hay terminal y espera a salir.
pub fn run() -> ExitCode {
    let mut engine = match start_engine() {
        Ok(engine) => engine,
        Err(code) => return code,
    };
    if crate::tui::is_tty() {
        return crate::tui::run_tui(&mut engine);
    }
    engine.observe_rewards(std::sync::Arc::new(|event, outcome| {
        if let Some(line) = crate::rewards::outcome_line(event, outcome) {
            // Si la salida se cierra no hay a quién avisar: se ignora el error.
            let _ = writeln!(io::stdout(), "{line}");
        }
    }));
    // La dirección del servidor se dice SIN el token: la consola se copia en capturas y registros.
    match engine.overlay_addr() {
        Some(addr) => println!("{}", overlay_line(addr)),
        None if engine.settings().overlay.enabled => println!(
            "overlays: no arrancaron (puerto ocupado o token ilegible); el motivo está en el registro."
        ),
        None => {}
    }
    if engine.music().is_some() {
        println!(
            "{}",
            music_line(
                &engine.settings().chat.prefix,
                &engine.settings().music.commands.request
            )
        );
    }
    // Se suscribe antes de arrancar los conectores para no perder los primeros eventos.
    let mut events_rx = engine.bus().subscribe("consola", CONSOLE_QUEUE);
    let handle = engine.runtime_handle();
    handle.spawn(async move {
        let mut stdout = io::stdout();
        while let Some(event) = events_rx.recv().await {
            // Si la salida se cierra (por ejemplo una tubería), se deja de imprimir sin entrar
            // en pánico.
            if writeln!(stdout, "{}", events::format_event(&event)).is_err() {
                break;
            }
        }
    });

    let started = engine.start_platforms(&credentials::all(), |platform, url| {
        println!(
            "{}: abre este enlace en el navegador y autoriza a SYON:\n\n{url}\n\nEsperando la autorización…",
            platform_label(platform)
        );
    });
    if started.is_empty() {
        eprintln!(
            "No hay plataformas activadas. Edita {} y añade, por ejemplo:\n\n[kick]\nenabled = true\nchannel = \"tu_canal\"\n\n[twitch]\nenabled = true",
            engine.paths().settings_file().display()
        );
        return failure();
    }
    let mut running = 0;
    for start in &started {
        let name = platform_label(start.platform);
        match &start.outcome {
            Ok(()) => {
                running += 1;
                println!("{name}: escuchando. Ctrl+C para salir.");
                for warning in &start.warnings {
                    let missing = credentials::for_platform(start.platform).err();
                    eprintln!("{}", warning_line(name, warning, missing.as_ref()));
                }
            }
            Err(PlatformStartError::MissingCredentials) => {
                // El engine no sabe de variables de entorno: el detalle lo da el binario.
                match credentials::for_platform(start.platform) {
                    Err(missing) => eprintln!("{name}: no arrancó: {missing}."),
                    Ok(_) => eprintln!("{name}: no arrancó: faltan credenciales."),
                }
            }
            Err(error) => eprintln!("{name}: no arrancó: {error}"),
        }
    }
    if running == 0 {
        return failure();
    }
    chat_input::spawn_reader(engine.chat_handle(), engine.chat_platforms());

    let waited = handle.block_on(tokio::signal::ctrl_c());
    if let Err(error) = &waited {
        eprintln!("No se pudo escuchar Ctrl+C: {error}");
    }
    engine.stop_platforms();
    if waited.is_ok() {
        ExitCode::SUCCESS
    } else {
        failure()
    }
}

/// `syon login <plataforma>`: deja lista la sesión, imprimiendo el enlace si hay que autorizar.
pub fn login(platform: Platform) -> ExitCode {
    let name = platform_label(platform);
    let app = match credentials::for_platform(platform) {
        Ok(app) => app,
        Err(missing) => {
            eprintln!("No se puede iniciar sesión en {name}: {missing}.");
            return failure();
        }
    };
    let engine = match start_engine() {
        Ok(engine) => engine,
        Err(code) => return code,
    };
    let result = engine.login(platform, &app, |url| {
        println!("Abre este enlace en el navegador y autoriza a SYON:\n\n{url}\n\nEsperando la autorización…");
    });
    match result {
        Ok(LoginOutcome::Restored) => println!("{name}: ya había una sesión vigente."),
        Ok(LoginOutcome::Refreshed) => println!("{name}: sesión renovada."),
        Ok(LoginOutcome::NewLogin) => println!("{name}: sesión iniciada y guardada."),
        Err(error) => {
            eprintln!("{name}: no se pudo iniciar sesión: {error}");
            return failure();
        }
    }
    ExitCode::SUCCESS
}

/// `syon tts <texto>`: sintetiza y reproduce una frase de prueba.
pub fn tts(text: &str) -> ExitCode {
    let mut engine = match start_engine() {
        Ok(engine) => engine,
        Err(code) => return code,
    };
    let Some(handle) = engine.start_tts() else {
        eprintln!("No se pudo iniciar la voz.");
        return failure();
    };
    match engine
        .runtime_handle()
        .block_on(handle.speak_and_wait(text))
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("No se pudo reproducir la frase: {error}");
            failure()
        }
    }
}

/// `syon music play <consulta>`: pide una pista como el streamer, la reproduce y espera a que
/// termine. Sirve para probar la música sin plataformas. Si la pista no se pudo abrir o reproducir,
/// el motivo queda en el registro y el comando termina con error.
pub fn music(command: MusicCommand) -> ExitCode {
    match command {
        MusicCommand::Play(query) => music_play(&query),
    }
}

fn music_play(query: &str) -> ExitCode {
    let mut engine = match start_engine() {
        Ok(engine) => engine,
        Err(code) => return code,
    };
    let Some(handle) = engine.start_music() else {
        eprintln!("No se pudo iniciar la música.");
        return failure();
    };
    let requested = match engine
        .runtime_handle()
        .block_on(handle.request(query, None))
    {
        Ok(requested) => requested,
        Err(error) => {
            eprintln!("No se pudo pedir la pista: {error}.");
            return failure();
        }
    };
    println!("{}", music_start_line(&requested.track));
    // Mientras haya una pista sonando o esperando, el comando sigue. Tomar la siguiente pasa de
    // «esperando» a «sonando» sin un instante intermedio, así que esta condición no se cumple antes
    // de tiempo.
    while handle.now_playing().is_some() || handle.upcoming_len() > 0 {
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    match handle.last_outcome() {
        Some(syon_app::PlayOutcome::Finished) | None => ExitCode::SUCCESS,
        Some(_) => {
            eprintln!("La pista no se pudo reproducir; el motivo está en el registro.");
            failure()
        }
    }
}

/// Línea de `syon music` con la pista que va a sonar.
pub(crate) fn music_start_line(track: &syon_app::Track) -> String {
    let seconds = track.duration.as_secs();
    let clock = format!("{}:{:02}", seconds / 60, seconds % 60);
    if track.artist.is_empty() {
        format!("Suena «{}» ({clock}).", track.title)
    } else {
        format!("Suena «{}» de {} ({clock}).", track.title, track.artist)
    }
}

/// Línea de `run` con los comandos de música del chat, si la música está activada.
pub(crate) fn music_line(prefix: &str, request: &str) -> String {
    format!("música: activada; en el chat, {prefix}{request} <canción o enlace de YouTube>")
}

/// Línea de `run` con la dirección de los overlays. Nunca lleva el token.
pub(crate) fn overlay_line(addr: std::net::SocketAddr) -> String {
    format!(
        "overlays: http://{addr} (las direcciones de cada página, con su token: syon overlay urls)"
    )
}

/// Texto de `syon overlay urls`: una línea por página, con su ruta y su dirección completa.
pub(crate) fn urls_text(urls: &OverlayUrls) -> String {
    let width = urls.pages.iter().map(|p| p.route.len()).max().unwrap_or(0);
    let mut text = String::new();
    for page in &urls.pages {
        text.push_str(&format!("{:<width$}  {}\n", page.route, page.url));
    }
    text.push_str("\nCada dirección lleva el token: no la compartas ni la pegues en capturas.");
    text
}

/// `syon overlay urls|token --regenerate`: no arranca el engine ni abre el puerto.
pub fn overlay(command: OverlayCommand) -> ExitCode {
    let paths = match AppPaths::from_system() {
        Ok(paths) => paths,
        Err(error) => {
            eprintln!("No se pudieron resolver las carpetas de SYON: {error}");
            return failure();
        }
    };
    match command {
        OverlayCommand::Urls => match overlay_urls(&paths) {
            Ok(urls) => {
                if !urls.enabled {
                    eprintln!(
                        "Aviso: [overlay] enabled es falso en settings.toml; `syon run` no arrancará el servidor."
                    );
                }
                println!("{}", urls_text(&urls));
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("{error}");
                failure()
            }
        },
        OverlayCommand::RegenerateToken => match load_or_create_overlay_token(&paths, true) {
            // El token nuevo no se imprime: se ve con `syon overlay urls`.
            Ok(_) => {
                println!(
                    "Token nuevo creado. Las direcciones anteriores ya no sirven: vuelve a copiarlas con `syon overlay urls`."
                );
                println!(
                    "Si `syon run` está en marcha, reinícialo para que el servidor use el token nuevo."
                );
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("{error}");
                failure()
            }
        },
    }
}

/// `syon rewards list|add|remove`: gestiona `rewards.sqlite3` sin arrancar el engine ni las plataformas.
pub fn rewards(command: RewardsCommand) -> ExitCode {
    let paths = match AppPaths::from_system() {
        Ok(paths) => paths,
        Err(error) => {
            eprintln!("No se pudieron resolver las carpetas de SYON: {error}");
            return failure();
        }
    };
    let store = SqliteRewardStore::new(paths.rewards_file());
    let ok = crate::rewards::execute(
        &store,
        command,
        &mut io::stdout().lock(),
        &mut io::stderr().lock(),
    );
    if ok { ExitCode::SUCCESS } else { failure() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_aviso_nombra_la_plataforma_y_las_variables_que_faltan() {
        let missing = credentials::Missing::Absent {
            id_variable: "SYON_KICK_CLIENT_ID",
            secret_variable: "SYON_KICK_CLIENT_SECRET",
        };
        let line = warning_line(
            "Kick",
            &PlatformStartWarning::AnonymousWithoutCredentials,
            Some(&missing),
        );
        assert!(line.starts_with("Kick: aviso: "), "{line}");
        assert!(line.contains("comandos no responderán"), "{line}");
        assert!(line.contains("SYON_KICK_CLIENT_ID"), "{line}");
    }

    #[test]
    fn sin_detalle_de_las_credenciales_el_aviso_sigue_diciendo_lo_esencial() {
        let line = warning_line(
            "Kick",
            &PlatformStartWarning::AnonymousWithoutCredentials,
            None,
        );
        assert!(line.contains("credenciales"), "{line}");
        assert!(!line.contains("Detalle"), "{line}");
    }

    #[test]
    fn la_linea_de_music_dice_titulo_artista_y_duracion() {
        let mut track = syon_app::Track {
            id: syon_app::VideoId::parse("dQw4w9WgXcQ").unwrap(),
            title: "Canción".into(),
            artist: String::new(),
            duration: std::time::Duration::from_secs(185),
            thumbnail: None,
        };
        assert_eq!(music_start_line(&track), "Suena «Canción» (3:05).");
        track.artist = "Alguien".into();
        assert_eq!(
            music_start_line(&track),
            "Suena «Canción» de Alguien (3:05)."
        );
    }

    #[test]
    fn la_linea_de_run_dice_el_comando_de_musica_del_chat() {
        assert_eq!(
            music_line("!", "sr"),
            "música: activada; en el chat, !sr <canción o enlace de YouTube>"
        );
    }

    #[test]
    fn la_linea_de_run_dice_la_direccion_sin_el_token() {
        let line = overlay_line("127.0.0.1:8090".parse().unwrap());
        assert!(
            line.starts_with("overlays: http://127.0.0.1:8090"),
            "{line}"
        );
        assert!(!line.contains("token="), "{line}");
        assert!(line.contains("syon overlay urls"), "{line}");
    }

    #[test]
    fn overlay_urls_lista_catorce_paginas_con_su_nombre_exacto() {
        let pages = [
            "rewards",
            "chat",
            "music",
            "widgets/shoutout",
            "widgets/emote-combo",
            "widgets/poll",
            "widgets/deaths",
            "widgets/score",
            "widgets/pinned",
            "widgets/chatters",
            "widgets/clock",
            "widgets/timer",
            "widgets/stopwatch",
            "widgets/emote-explosion",
        ]
        .map(|route| syon_engine::OverlayPage {
            route: route.to_owned(),
            url: format!("http://127.0.0.1:8090/{route}?token=abc"),
        })
        .to_vec();
        let text = urls_text(&OverlayUrls {
            enabled: true,
            pages,
        });
        let lines: Vec<&str> = text.lines().take_while(|l| !l.is_empty()).collect();
        assert_eq!(lines.len(), 14);
        assert!(lines[0].starts_with("rewards"));
        assert!(lines[13].contains("/widgets/emote-explosion?token=abc"));
    }
}
