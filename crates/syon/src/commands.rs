//! Los comandos `run`, `login`, `tts`, `music`, `rewards`, `overlay` y `webhooks`. Devuelven el código de salida del proceso.

use crate::{
    chat_input,
    cli::{
        ImportCommand, MusicCommand, OverlayCommand, PlaylistCommand, RewardsCommand,
        WebhooksCommand,
    },
    credentials, events,
    rewards::available_list,
};
use std::{
    io::{self, Write},
    process::ExitCode,
    sync::mpsc,
    time::Duration,
};
use syon_app::{RewardBook, RewardKey, RewardStore};
use syon_domain::Platform;
use syon_engine::{
    AppPaths, CatalogStartError, Engine, LoginOutcome, OverlayUrls, PlatformStartError,
    PlatformStartWarning, load_or_create_overlay_token, migrate_layout, overlay_urls,
};
use syon_storage_credentials::TomlWebhookStore;
use syon_storage_sqlite::SqliteRewardStore;
use syon_webhook_reqwest::ReqwestWebhookSender;

/// Lo que se espera la respuesta de una plataforma al listar sus recompensas.
const CATALOG_TIMEOUT: Duration = Duration::from_secs(60);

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

/// Carpetas para las órdenes que no arrancan el engine. Migra antes los archivos de versiones anteriores,
/// para no leer ni escribir en una ubicación vacía.
fn local_paths() -> Option<AppPaths> {
    let paths = match AppPaths::from_system() {
        Ok(paths) => paths,
        Err(error) => {
            eprintln!("No se pudieron resolver las carpetas de SYON: {error}");
            return None;
        }
    };
    for note in migrate_layout(&paths) {
        eprintln!("{}", note.message);
    }
    Some(paths)
}

pub(crate) fn platform_label(platform: Platform) -> &'static str {
    match platform {
        Platform::Kick => "Kick",
        Platform::Twitch => "Twitch",
        Platform::YouTube => "YouTube",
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

/// `syon ui`: arranca el engine, se lo entrega a la interfaz gráfica y espera a que se cierre la ventana.
pub fn ui() -> ExitCode {
    match start_engine() {
        Ok(mut engine) => {
            match credentials::gif() {
                Ok(Some(config)) => engine.start_gifs(config),
                Ok(None) => {}
                Err(reason) => eprintln!("!gif desactivado: {reason}"),
            }
            if let Some(key) = credentials::report_key() {
                engine.start_reports(&key);
            }
            syon_ui::run(engine, credentials::all(), env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Err(code) => code,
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

/// `syon music play <consulta>` y `syon music playlist …`: prueban y gestionan la música sin
/// plataformas. Lo que suena espera a que termine; si una pista no se pudo abrir o reproducir, el
/// motivo queda en el registro y el comando termina con error.
pub fn music(command: MusicCommand) -> ExitCode {
    let (engine, handle) = match start_music_engine() {
        Ok(started) => started,
        Err(code) => return code,
    };
    let runtime = engine.runtime_handle();
    match command {
        MusicCommand::Play(query) => match runtime.block_on(handle.request(&query, None)) {
            Ok(requested) => {
                println!("{}", music_start_line(&requested.track));
                wait_for_music(&handle)
            }
            Err(error) => {
                eprintln!("No se pudo pedir la pista: {error}.");
                failure()
            }
        },
        MusicCommand::Playlist(command) => playlist(&runtime, &handle, command),
    }
}

fn start_music_engine() -> Result<(Engine, syon_engine::MusicHandle), ExitCode> {
    let mut engine = start_engine()?;
    match engine.start_music() {
        Some(handle) => Ok((engine, handle)),
        None => {
            eprintln!("No se pudo iniciar la música.");
            Err(failure())
        }
    }
}

/// Espera a que no quede nada sonando ni esperando y devuelve el código según cómo terminó lo
/// último. Tomar la siguiente pista pasa de «esperando» a «sonando» sin un instante intermedio, así
/// que la espera no termina antes de tiempo.
fn wait_for_music(handle: &syon_engine::MusicHandle) -> ExitCode {
    while handle.now_playing().is_some() || handle.upcoming_len() > 0 {
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    match handle.last_outcome() {
        Some(syon_app::PlayOutcome::Finished) | None => ExitCode::SUCCESS,
        Some(_) => {
            match handle.last_failure() {
                Some(reason) => eprintln!("La pista no se pudo reproducir: {reason}."),
                None => eprintln!("La pista no se pudo reproducir; el motivo está en el registro."),
            }
            failure()
        }
    }
}

fn playlist(
    runtime: &tokio::runtime::Handle,
    handle: &syon_engine::MusicHandle,
    command: PlaylistCommand,
) -> ExitCode {
    let report = |error: syon_engine::PlaylistError| {
        eprintln!("No se pudo completar: {error}.");
        failure()
    };
    match command {
        PlaylistCommand::List(None) => match handle.playlists() {
            Ok(all) => {
                println!("{}", playlists_text(&all));
                ExitCode::SUCCESS
            }
            Err(error) => report(error),
        },
        PlaylistCommand::List(Some(name)) => match handle.playlist_tracks(&name) {
            Ok(tracks) => {
                println!("{}", playlist_tracks_text(&name, &tracks));
                ExitCode::SUCCESS
            }
            Err(error) => report(error),
        },
        PlaylistCommand::Create(name) => match handle.create_playlist(&name) {
            Ok(()) => {
                println!("Playlist «{}» creada.", name.trim());
                ExitCode::SUCCESS
            }
            Err(error) => report(error),
        },
        PlaylistCommand::Add { name, query } => {
            match runtime.block_on(handle.add_to_playlist(&name, &query)) {
                Ok(track) => {
                    println!("Añadida «{}» a «{}».", track.title, name.trim());
                    ExitCode::SUCCESS
                }
                Err(error) => report(error),
            }
        }
        PlaylistCommand::Remove { name, position } => {
            match handle.remove_from_playlist(&name, position) {
                Ok(track) => {
                    println!("Quitada «{}» de «{}».", track.title, name.trim());
                    ExitCode::SUCCESS
                }
                Err(error) => report(error),
            }
        }
        PlaylistCommand::Play { name, first } => match handle.play_playlist(&name, first) {
            Ok(played) if played.queued == 0 => {
                eprintln!("{}", playlist_play_text(&name, played));
                failure()
            }
            Ok(played) => {
                println!("{}", playlist_play_text(&name, played));
                wait_for_music(handle)
            }
            Err(error) => report(error),
        },
    }
}

/// `m:ss` de una duración.
fn clock(duration: std::time::Duration) -> String {
    let seconds = duration.as_secs();
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// Línea de `syon music play` con la pista que va a sonar.
pub(crate) fn music_start_line(track: &syon_app::Track) -> String {
    let clock = clock(track.duration);
    if track.artist.is_empty() {
        format!("Suena «{}» ({clock}).", track.title)
    } else {
        format!("Suena «{}» de {} ({clock}).", track.title, track.artist)
    }
}

/// Texto de `syon music playlist list`: una línea por playlist.
pub(crate) fn playlists_text(all: &[syon_app::PlaylistSummary]) -> String {
    if all.is_empty() {
        return "No hay playlists. Crea una con: syon music playlist create \"<nombre>\""
            .to_owned();
    }
    all.iter()
        .map(|playlist| {
            let noun = if playlist.tracks == 1 {
                "pista"
            } else {
                "pistas"
            };
            format!("{} ({} {noun})", playlist.name, playlist.tracks)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Texto de `syon music playlist list "<nombre>"`: las pistas con su posición.
pub(crate) fn playlist_tracks_text(name: &str, tracks: &[syon_app::Track]) -> String {
    if tracks.is_empty() {
        return format!("La playlist «{}» no tiene pistas.", name.trim());
    }
    tracks
        .iter()
        .enumerate()
        .map(|(index, track)| {
            let artist = if track.artist.is_empty() {
                String::new()
            } else {
                format!(" — {}", track.artist)
            };
            format!(
                "{}. {}{artist} ({})",
                index + 1,
                track.title,
                clock(track.duration)
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Línea de `syon music playlist play` con lo que entró a la cola.
pub(crate) fn playlist_play_text(name: &str, played: syon_engine::PlaylistPlay) -> String {
    let name = name.trim();
    if played.queued == 0 {
        return format!(
            "No entró ninguna pista de «{name}»: la cola está llena o la playlist no tiene pistas."
        );
    }
    let mut text = if played.queued == 1 {
        format!("Encolada 1 pista de «{name}».")
    } else {
        format!("Encoladas {} pistas de «{name}».", played.queued)
    };
    match played.skipped {
        0 => {}
        1 => text.push_str(" 1 no entró."),
        skipped => text.push_str(&format!(" {skipped} no entraron.")),
    }
    text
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
    let Some(paths) = local_paths() else {
        return failure();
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

/// `syon import minikick`: importa del respaldo de MiniKick sin arrancar el engine ni las plataformas. Un `syon run` o
/// una interfaz abiertos no ven los cambios hasta reiniciarse.
pub fn import(command: ImportCommand) -> ExitCode {
    let Some(paths) = local_paths() else {
        return failure();
    };
    let store = SqliteRewardStore::new(paths.database_file());
    let ImportCommand::Minikick(minikick) = command;
    let ok = crate::import::execute(
        &minikick,
        &paths.settings_file(),
        &store,
        &mut io::stdout().lock(),
        &mut io::stderr().lock(),
    );
    if ok { ExitCode::SUCCESS } else { failure() }
}

/// `syon rewards list|add|remove`: gestiona `syon.sqlite3` sin arrancar el engine ni las plataformas.
/// `syon webhooks`: gestiona `webhooks.toml` sin arrancar el engine. Un `syon run` en marcha no ve los
/// cambios hasta que se escribe `/webhooks reload`.
pub fn webhooks(command: WebhooksCommand) -> ExitCode {
    let Some(paths) = local_paths() else {
        return failure();
    };
    let sender = match ReqwestWebhookSender::new() {
        Ok(sender) => sender,
        Err(error) => {
            eprintln!("No se pudo crear el cliente HTTP: {error}");
            return failure();
        }
    };
    let mutates = !matches!(
        command,
        WebhooksCommand::List | WebhooksCommand::Test { .. }
    );
    let store = TomlWebhookStore::new(paths.webhooks_file());
    let ok = crate::webhooks::execute(
        &store,
        &sender,
        command,
        &mut io::stdin().lock(),
        &mut io::stdout().lock(),
        &mut io::stderr().lock(),
    );
    if ok && mutates {
        println!("Si `syon run` está en marcha, escribe /webhooks reload para aplicar el cambio.");
    }
    if ok { ExitCode::SUCCESS } else { failure() }
}

pub fn rewards(command: RewardsCommand) -> ExitCode {
    if let RewardsCommand::Available { platform } = command {
        return rewards_available(platform);
    }
    let Some(paths) = local_paths() else {
        return failure();
    };
    let store = SqliteRewardStore::new(paths.database_file());
    let ok = crate::rewards::execute(
        &store,
        command,
        &mut io::stdout().lock(),
        &mut io::stderr().lock(),
    );
    if ok { ExitCode::SUCCESS } else { failure() }
}

/// `syon rewards available [kick|twitch]`: lista las recompensas de puntos que ya tiene el canal, con la sesión
/// guardada y sin abrir el navegador (P56). Sin plataforma, las activadas en los ajustes. Sale con error si
/// alguna no se pudo consultar, aunque muestre las demás.
fn rewards_available(platform: Option<Platform>) -> ExitCode {
    let engine = match start_engine() {
        Ok(engine) => engine,
        Err(code) => return code,
    };
    let platforms = match platform {
        Some(platform) => vec![platform],
        None => {
            let settings = engine.settings();
            [
                (Platform::Kick, settings.kick.enabled),
                (Platform::Twitch, settings.twitch.enabled),
            ]
            .into_iter()
            .filter_map(|(platform, enabled)| enabled.then_some(platform))
            .collect()
        }
    };
    if platforms.is_empty() {
        eprintln!("No hay plataformas activadas. Indica una: syon rewards available <kick|twitch>");
        return failure();
    }
    let store = SqliteRewardStore::new(engine.paths().database_file());
    let (book, _) =
        RewardBook::from_mappings(store.load().map(|load| load.mappings).unwrap_or_default());
    let mut all_listed = true;
    for start in engine.start_reward_catalogs(&platforms, &credentials::all()) {
        let platform = start.platform;
        if let Err(error) = &start.outcome {
            all_listed = false;
            let missing = credentials::for_platform(platform).err();
            eprintln!("{}", catalog_start_line(platform, error, missing.as_ref()));
            continue;
        }
        let (tx, rx) = mpsc::channel();
        engine.list_platform_rewards(platform, move |result| {
            let _ = tx.send(result);
        });
        match rx.recv_timeout(CATALOG_TIMEOUT) {
            Ok(Ok(rewards)) => {
                let text = available_list(platform, &rewards, |title| {
                    let key = RewardKey::new(platform, title).ok()?;
                    let mapping = book.find(&key)?;
                    mapping
                        .media()
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                });
                println!("{text}");
            }
            Ok(Err(error)) => {
                all_listed = false;
                eprintln!(
                    "{}: {}",
                    platform_label(platform),
                    events::sanitize(&error.to_string())
                );
            }
            Err(_) => {
                all_listed = false;
                eprintln!(
                    "{}: la plataforma no respondió a tiempo.",
                    platform_label(platform)
                );
            }
        }
    }
    if all_listed {
        ExitCode::SUCCESS
    } else {
        failure()
    }
}

/// Línea de `stderr` de una plataforma cuyo catálogo no se pudo preparar. El engine no sabe de variables de
/// entorno ni del nombre del comando de inicio de sesión: eso lo añade el binario.
fn catalog_start_line(
    platform: Platform,
    error: &CatalogStartError,
    missing: Option<&credentials::Missing>,
) -> String {
    let name = platform_label(platform);
    match error {
        CatalogStartError::MissingCredentials => match missing {
            Some(missing) => format!("{name}: {error}. Detalle: {missing}."),
            None => format!("{name}: {error}."),
        },
        CatalogStartError::NoSession => format!(
            "{name}: {error}. Ejecuta `syon login {}` y vuelve a intentarlo.",
            name.to_ascii_lowercase()
        ),
        CatalogStartError::Failed(detail) => format!("{name}: {}", events::sanitize(detail)),
    }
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
    fn el_texto_de_las_playlists_cuenta_pistas_y_dice_como_crear_la_primera() {
        assert!(playlists_text(&[]).contains("syon music playlist create"));
        let all = [
            syon_app::PlaylistSummary {
                name: "rock".into(),
                tracks: 1,
            },
            syon_app::PlaylistSummary {
                name: "pop".into(),
                tracks: 12,
            },
        ];
        assert_eq!(playlists_text(&all), "rock (1 pista)\npop (12 pistas)");
    }

    #[test]
    fn el_texto_de_una_playlist_numera_las_pistas() {
        let track = |title: &str, artist: &str, seconds: u64| syon_app::Track {
            id: syon_app::VideoId::parse("dQw4w9WgXcQ").unwrap(),
            title: title.into(),
            artist: artist.into(),
            duration: std::time::Duration::from_secs(seconds),
            thumbnail: None,
        };
        assert_eq!(
            playlist_tracks_text(" rock ", &[]),
            "La playlist «rock» no tiene pistas."
        );
        assert_eq!(
            playlist_tracks_text("rock", &[track("A", "Alguien", 65), track("B", "", 3600)]),
            "1. A — Alguien (1:05)\n2. B (60:00)"
        );
    }

    #[test]
    fn el_texto_de_reproducir_una_playlist_dice_cuantas_entraron() {
        let played = |queued, skipped| syon_engine::PlaylistPlay { queued, skipped };
        assert_eq!(
            playlist_play_text("rock", played(3, 0)),
            "Encoladas 3 pistas de «rock»."
        );
        assert_eq!(
            playlist_play_text("rock", played(2, 1)),
            "Encoladas 2 pistas de «rock». 1 no entró."
        );
        assert_eq!(
            playlist_play_text("rock", played(1, 3)),
            "Encolada 1 pista de «rock». 3 no entraron."
        );
        assert!(playlist_play_text("rock", played(0, 4)).starts_with("No entró ninguna pista"));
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

    #[test]
    fn la_linea_de_un_catalogo_sin_preparar_dice_que_hacer() {
        let no_session = catalog_start_line(Platform::Kick, &CatalogStartError::NoSession, None);
        assert!(no_session.starts_with("Kick: "), "{no_session}");
        assert!(no_session.contains("`syon login kick`"), "{no_session}");

        let missing = credentials::Missing::Absent {
            id_variable: "SYON_TWITCH_CLIENT_ID",
            secret_variable: "SYON_TWITCH_CLIENT_SECRET",
        };
        let line = catalog_start_line(
            Platform::Twitch,
            &CatalogStartError::MissingCredentials,
            Some(&missing),
        );
        assert!(line.contains("SYON_TWITCH_CLIENT_ID"), "{line}");

        let failed = catalog_start_line(
            Platform::Twitch,
            &CatalogStartError::Failed("fallo\u{1b}[31m".to_owned()),
            None,
        );
        assert!(!failed.contains('\u{1b}'), "sin caracteres de control");
    }
}
