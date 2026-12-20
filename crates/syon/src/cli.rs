use std::{path::PathBuf, time::Duration};
use syon_app::{
    DurationChange, ImportCategory, RewardPosition, WebhookEventType, WebhookFormat,
    WebhookPlatform,
};
use syon_domain::Platform;

/// Lo que la persona pidió en la línea de comandos.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Arrancar las plataformas activadas y mostrar los eventos.
    Run,
    /// Abrir la interfaz gráfica (F9).
    Ui,
    /// Dejar lista la sesión de una plataforma.
    Login(Platform),
    /// Sintetizar y reproducir una frase de prueba.
    Tts(String),
    /// Probar y gestionar la música sin interfaz.
    Music(MusicCommand),
    /// Gestionar las asociaciones de recompensas.
    Rewards(RewardsCommand),
    /// Direcciones y token de los overlays.
    Overlay(OverlayCommand),
    /// Gestionar los destinos de los webhooks salientes.
    Webhooks(WebhooksCommand),
    /// Importar la configuración de otra aplicación.
    Import(ImportCommand),
    /// Imprimir la versión.
    Version,
    /// Imprimir el uso.
    Help,
}

/// Acción de `syon music`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MusicCommand {
    /// Buscar o abrir una pista, reproducirla y esperar a que termine.
    Play(String),
    /// Gestionar las playlists.
    Playlist(PlaylistCommand),
}

/// Acción de `syon music playlist`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaylistCommand {
    /// Mostrar las playlists o, con nombre, las pistas de una.
    List(Option<String>),
    /// Crear una playlist vacía.
    Create(String),
    /// Añadir una pista, buscada o por enlace, al final.
    Add {
        /// Nombre de la playlist.
        name: String,
        /// Búsqueda o enlace de YouTube.
        query: String,
    },
    /// Quitar la pista en una posición, desde 1.
    Remove {
        /// Nombre de la playlist.
        name: String,
        /// Posición de la pista.
        position: usize,
    },
    /// Encolarla y reproducirla; con `--first`, por delante de lo que espera.
    Play {
        /// Nombre de la playlist.
        name: String,
        /// `--first`.
        first: bool,
    },
}

/// Origen de `syon import`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportCommand {
    /// El respaldo JSON de MiniKick.
    Minikick(MinikickImport),
}

/// Datos de `syon import minikick`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MinikickImport {
    /// Archivo de respaldo (`MiniKick_Backup_<fecha>.json`).
    pub path: PathBuf,
    /// `--apply`: escribir. Sin él solo se muestra la vista previa.
    pub apply: bool,
    /// `--replace`: sustituir lo que ya existe con la misma clave en lugar de omitirlo.
    pub replace: bool,
    /// `--only`: importar solo estas categorías; sin él, todas.
    pub only: Option<Vec<ImportCategory>>,
}

/// Acción de `syon rewards`.
#[derive(Debug, Clone, PartialEq)]
pub enum RewardsCommand {
    /// Mostrar las asociaciones.
    List,
    /// Añadir una asociación o sustituir la de la misma recompensa.
    Add(RewardAdd),
    /// Cambiar solo algunos datos de una asociación existente.
    Edit(RewardEdit),
    /// Quitar la asociación de una recompensa.
    Remove {
        /// Plataforma de la recompensa.
        platform: Platform,
        /// Título tal como lo escribió la persona.
        title: String,
    },
    /// Listar las recompensas de puntos que ya tiene el canal en las plataformas (P56). Sin plataforma, las
    /// activadas en los ajustes.
    Available {
        /// Plataforma a consultar, si se indicó.
        platform: Option<Platform>,
    },
}

/// Acción de `syon webhooks`. Los destinos se eligen por su nombre o su identificador.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebhooksCommand {
    /// Mostrar los destinos, sin dirección ni secreto.
    List,
    /// Añadir un destino. La dirección se lee de la entrada estándar.
    Add(WebhookAdd),
    /// Quitar un destino.
    Remove {
        /// Nombre o identificador.
        target: String,
    },
    /// Activar un destino.
    Enable {
        /// Nombre o identificador.
        target: String,
    },
    /// Desactivar un destino sin borrarlo.
    Disable {
        /// Nombre o identificador.
        target: String,
    },
    /// Enviar un evento de prueba a un destino.
    Test {
        /// Nombre o identificador.
        target: String,
    },
}

/// Datos de `syon webhooks add`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebhookAdd {
    /// Nombre del destino.
    pub name: String,
    /// `--format`, `generic` por defecto.
    pub format: WebhookFormat,
    /// `--events`, al menos uno.
    pub events: Vec<WebhookEventType>,
    /// `--platforms`, `kick` y `twitch` por defecto.
    pub platforms: Vec<WebhookPlatform>,
    /// `--generate-secret`: crea un secreto de firma y lo muestra una sola vez.
    pub generate_secret: bool,
}

/// Acción de `syon overlay`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverlayCommand {
    /// Mostrar las direcciones de las catorce páginas, con su token.
    Urls,
    /// Crear un token nuevo, lo que invalida las direcciones pegadas en OBS.
    RegenerateToken,
}

/// Datos de `syon rewards add`. Lo que no se indica toma el valor por defecto de `RewardDisplay`.
#[derive(Debug, Clone, PartialEq)]
pub struct RewardAdd {
    /// Plataforma de la recompensa.
    pub platform: Platform,
    /// Título tal como lo escribió la persona.
    pub title: String,
    /// Archivo de imagen, vídeo o audio.
    pub media: PathBuf,
    /// `--volume`, de 0 a 1.
    pub volume: Option<f32>,
    /// `--scale`, mayor que cero.
    pub scale: Option<f32>,
    /// `--pos X,Y` o `--random`.
    pub position: Option<RewardPosition>,
    /// `--duration S`: segundos que se muestra una imagen.
    pub duration: Option<Duration>,
}

/// Datos de `syon rewards edit`. Lo que no se indica se queda como está.
#[derive(Debug, Clone, PartialEq)]
pub struct RewardEdit {
    /// Plataforma de la recompensa.
    pub platform: Platform,
    /// Título actual de la asociación.
    pub title: String,
    /// `--rename`: título nuevo, para cuando la recompensa se llama distinto en la plataforma.
    pub rename: Option<String>,
    /// `--media`: otro archivo de imagen, vídeo o audio.
    pub media: Option<PathBuf>,
    /// `--volume`, de 0 a 1.
    pub volume: Option<f32>,
    /// `--scale`, mayor que cero.
    pub scale: Option<f32>,
    /// `--pos X,Y` o `--random`.
    pub position: Option<RewardPosition>,
    /// `--duration S` o `--no-duration`.
    pub duration: DurationChange,
}

/// Texto de uso, también el de `--help`.
pub const USAGE: &str = "\
Uso:
  syon [run]              arranca las plataformas activadas y muestra los eventos
  syon ui                 abre la interfaz gráfica (en desarrollo)
  syon login <kick|twitch>  deja lista la sesión de la plataforma
  syon tts <texto>        sintetiza y reproduce una frase de prueba
  syon music play <canción o enlace de YouTube>
                          busca una pista, la reproduce y espera a que termine
  syon music playlist list [\"<nombre>\"]
                          muestra las playlists o, con nombre, sus pistas
  syon music playlist create \"<nombre>\"
                          crea una playlist vacía
  syon music playlist add \"<nombre>\" <canción o enlace de YouTube>
                          añade una pista al final de la playlist
  syon music playlist remove \"<nombre>\" <posición>
                          quita la pista en esa posición (desde 1)
  syon music playlist play \"<nombre>\" [--first]
                          la encola, por delante con --first, y espera a que termine
  syon rewards list       muestra las asociaciones de recompensas
  syon rewards add <kick|twitch> \"<título>\" <archivo> [--volume N] [--scale N] [--pos X,Y|--random] [--duration S]
                          añade o sustituye entera la asociación de una recompensa
  syon rewards edit <kick|twitch> \"<título>\" [--media <archivo>] [--rename \"<título>\"] [--volume N]
                    [--scale N] [--pos X,Y|--random] [--duration S|--no-duration]
                          cambia solo lo indicado de una asociación que ya existe
  syon rewards remove <kick|twitch> \"<título>\"
                          quita la asociación de una recompensa
  syon webhooks list      muestra los destinos de webhooks, sin dirección ni secreto
  syon webhooks add <nombre> --events <lista> [--format generic|discord] [--platforms <lista>] [--generate-secret]
                          añade un destino; la dirección se lee de la entrada estándar, no como argumento
  syon webhooks remove|enable|disable|test <nombre|id>
                          quita, activa, desactiva o prueba un destino
  syon rewards available [kick|twitch]
                          lista las recompensas de puntos que ya tiene el canal (usa la sesión guardada;
                          sin plataforma, las activadas en los ajustes)
  syon import minikick <archivo> [--only rewards,commands,builtins,timers] [--replace] [--apply]
                          importa recompensas, comandos y temporizadores del respaldo JSON de MiniKick;
                          sin --apply solo muestra la vista previa y no escribe nada. Lo que ya existe se
                          omite, salvo con --replace. Antes de escribir copia settings.toml como
                          settings.toml.antes-de-importar
  syon overlay urls       muestra las direcciones de las 14 páginas de overlay, con su token
  syon overlay token --regenerate
                          crea un token nuevo; las direcciones pegadas en OBS dejan de servir
  syon --version          muestra la versión
  syon --help             muestra este texto";

/// Interpreta los argumentos (sin el nombre del programa). El error es un mensaje para la persona.
pub fn parse<I, S>(args: I) -> Result<Command, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let args: Vec<String> = args.into_iter().map(|a| a.as_ref().to_owned()).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        [] | ["run"] => Ok(Command::Run),
        ["ui"] => Ok(Command::Ui),
        ["--version" | "-V"] => Ok(Command::Version),
        ["--help" | "-h" | "help"] => Ok(Command::Help),
        ["login", platform] => parse_platform(platform).map(Command::Login),
        ["login"] => Err("falta la plataforma: syon login <kick|twitch>".to_owned()),
        ["tts"] => Err("falta el texto: syon tts <texto>".to_owned()),
        ["tts", rest @ ..] => Ok(Command::Tts(rest.join(" "))),
        ["music", rest @ ..] => parse_music(rest).map(Command::Music),
        ["rewards", rest @ ..] => parse_rewards(rest).map(Command::Rewards),
        ["overlay", rest @ ..] => parse_overlay(rest).map(Command::Overlay),
        ["webhooks", rest @ ..] => parse_webhooks(rest).map(Command::Webhooks),
        ["import", rest @ ..] => parse_import(rest).map(Command::Import),
        [other, ..] => Err(format!("argumento no reconocido: {}", show(other))),
    }
}

const IMPORT_USAGE: &str = "uso: syon import minikick <archivo> [--only rewards,commands,builtins,timers] \
[--replace] [--apply]";

/// Interpreta `syon import minikick <archivo> [--only <lista>] [--replace] [--apply]`.
pub(crate) fn parse_import(args: &[&str]) -> Result<ImportCommand, String> {
    match args {
        [] => Err(format!("falta el origen: {IMPORT_USAGE}")),
        ["minikick", rest @ ..] => parse_minikick_import(rest).map(ImportCommand::Minikick),
        [other, ..] => Err(format!(
            "origen desconocido: {} (por ahora solo minikick)",
            show(other)
        )),
    }
}

fn parse_minikick_import(args: &[&str]) -> Result<MinikickImport, String> {
    let mut path: Option<&str> = None;
    let mut apply = false;
    let mut replace = false;
    let mut only: Option<Vec<ImportCategory>> = None;
    let mut rest = args.iter().copied();
    while let Some(arg) = rest.next() {
        match arg {
            "--apply" => apply = true,
            "--replace" => replace = true,
            "--only" => {
                let value = rest
                    .next()
                    .ok_or_else(|| format!("--only necesita una lista: {IMPORT_USAGE}"))?;
                if only.replace(parse_categories(value)?).is_some() {
                    return Err("--only está repetida".to_owned());
                }
            }
            option if option.starts_with("--") => {
                return Err(format!("opción desconocida: {}", show(option)));
            }
            file => {
                if path.replace(file).is_some() {
                    return Err(format!(
                        "sobra un argumento: {} ({IMPORT_USAGE})",
                        show(file)
                    ));
                }
            }
        }
    }
    let path = path.ok_or_else(|| IMPORT_USAGE.to_owned())?;
    Ok(MinikickImport {
        path: PathBuf::from(path),
        apply,
        replace,
        only,
    })
}

fn parse_categories(value: &str) -> Result<Vec<ImportCategory>, String> {
    let mut categories = Vec::new();
    for item in value.split(',').map(str::trim) {
        let category = ImportCategory::ALL
            .into_iter()
            .find(|category| category.key() == item.to_ascii_lowercase())
            .ok_or_else(|| {
                format!(
                    "--only: {} no es una categoría (usa rewards, commands, builtins o timers)",
                    show(item)
                )
            })?;
        if !categories.contains(&category) {
            categories.push(category);
        }
    }
    Ok(categories)
}

const WEBHOOK_ADD_USAGE: &str = "uso: syon webhooks add <nombre> --events <lista> \
[--format generic|discord] [--platforms <lista>] [--generate-secret]";

/// Interpreta `list`, `add`, `remove`, `enable`, `disable` y `test`.
pub(crate) fn parse_webhooks(args: &[&str]) -> Result<WebhooksCommand, String> {
    let one_target = |action: &str, rest: &[&str]| match rest {
        [target] if !target.trim().is_empty() => Ok((*target).to_owned()),
        _ => Err(format!("uso: syon webhooks {action} <nombre|id>")),
    };
    match args {
        [] => {
            Err("falta la acción: syon webhooks <list|add|remove|enable|disable|test>".to_owned())
        }
        ["list"] => Ok(WebhooksCommand::List),
        ["list", extra, ..] => Err(format!("argumento no reconocido: {}", show(extra))),
        ["add", rest @ ..] => parse_webhook_add(rest).map(WebhooksCommand::Add),
        ["remove", rest @ ..] => {
            one_target("remove", rest).map(|target| WebhooksCommand::Remove { target })
        }
        ["enable", rest @ ..] => {
            one_target("enable", rest).map(|target| WebhooksCommand::Enable { target })
        }
        ["disable", rest @ ..] => {
            one_target("disable", rest).map(|target| WebhooksCommand::Disable { target })
        }
        ["test", rest @ ..] => {
            one_target("test", rest).map(|target| WebhooksCommand::Test { target })
        }
        [other, ..] => Err(format!(
            "acción desconocida: {} (usa list, add, remove, enable, disable o test)",
            show(other)
        )),
    }
}

fn parse_list<T>(
    value: &str,
    option: &str,
    parse: impl Fn(&str) -> Option<T>,
    valid: &str,
) -> Result<Vec<T>, String> {
    let items = value
        .split(',')
        .map(str::trim)
        .map(|item| {
            parse(&item.to_ascii_lowercase())
                .ok_or_else(|| format!("{option}: {} no es válido (usa {valid})", show(item)))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(items)
}

fn parse_webhook_add(args: &[&str]) -> Result<WebhookAdd, String> {
    let mut name = None;
    let mut format = WebhookFormat::Generic;
    let mut events = None;
    let mut platforms = None;
    let mut generate_secret = false;
    let mut args = args.iter();
    while let Some(&arg) = args.next() {
        match arg {
            "--generate-secret" => generate_secret = true,
            "--format" | "--events" | "--platforms" => {
                let Some(&value) = args.next() else {
                    return Err(format!("{arg} necesita un valor\n{WEBHOOK_ADD_USAGE}"));
                };
                match arg {
                    "--format" => {
                        format =
                            WebhookFormat::parse(&value.to_ascii_lowercase()).ok_or_else(|| {
                                format!(
                                    "--format: {} no es válido (usa generic o discord)",
                                    show(value)
                                )
                            })?;
                    }
                    "--events" => {
                        events = Some(parse_list(
                            value,
                            "--events",
                            |name| {
                                WebhookEventType::parse(name)
                                    .filter(|kind| *kind != WebhookEventType::Test)
                            },
                            &event_names(),
                        )?);
                    }
                    _ => {
                        platforms = Some(parse_list(
                            value,
                            "--platforms",
                            WebhookPlatform::parse,
                            "kick, twitch o app",
                        )?);
                    }
                }
            }
            option if option.starts_with("--") => {
                return Err(format!(
                    "opción desconocida: {}\n{WEBHOOK_ADD_USAGE}",
                    show(option)
                ));
            }
            positional if name.is_none() => name = Some(positional.to_owned()),
            extra => {
                return Err(format!(
                    "argumento no reconocido: {}\n{WEBHOOK_ADD_USAGE}",
                    show(extra)
                ));
            }
        }
    }
    let name = name
        .filter(|name| !name.trim().is_empty())
        .ok_or_else(|| WEBHOOK_ADD_USAGE.to_owned())?;
    let events = events.ok_or_else(|| {
        format!(
            "falta --events (al menos un evento: {})\n{WEBHOOK_ADD_USAGE}",
            event_names()
        )
    })?;
    let platforms =
        platforms.unwrap_or_else(|| vec![WebhookPlatform::Kick, WebhookPlatform::Twitch]);
    if format == WebhookFormat::Discord && generate_secret {
        return Err("los destinos de Discord no se firman: quita --generate-secret".to_owned());
    }
    Ok(WebhookAdd {
        name,
        format,
        events,
        platforms,
        generate_secret,
    })
}

fn event_names() -> String {
    syon_app::SUBSCRIBABLE_WEBHOOK_EVENTS
        .map(WebhookEventType::as_str)
        .join(", ")
}

pub(crate) fn parse_music(args: &[&str]) -> Result<MusicCommand, String> {
    match args {
        [] => Err("falta la acción: syon music play <canción o enlace de YouTube>".to_owned()),
        ["play"] => {
            Err("falta la canción: syon music play <canción o enlace de YouTube>".to_owned())
        }
        ["play", rest @ ..] => Ok(MusicCommand::Play(rest.join(" "))),
        ["playlist", rest @ ..] => parse_playlist(rest).map(MusicCommand::Playlist),
        [other, ..] => Err(format!(
            "acción desconocida: {} (usa play o playlist)",
            show(other)
        )),
    }
}

const PLAYLIST_USAGE: &str = "uso: syon music playlist <list|create|add|remove|play>";

pub(crate) fn parse_playlist(args: &[&str]) -> Result<PlaylistCommand, String> {
    match args {
        [] => Err(format!("falta la acción: {PLAYLIST_USAGE}")),
        ["list"] => Ok(PlaylistCommand::List(None)),
        ["list", name] => Ok(PlaylistCommand::List(Some((*name).to_owned()))),
        ["list", _, extra, ..] => Err(format!("argumento no reconocido: {}", show(extra))),
        ["create", name] => Ok(PlaylistCommand::Create((*name).to_owned())),
        ["create"] => Err("falta el nombre: syon music playlist create \"<nombre>\"".to_owned()),
        ["create", _, extra, ..] => Err(format!("argumento no reconocido: {}", show(extra))),
        ["add", name, query @ ..] if !query.is_empty() => Ok(PlaylistCommand::Add {
            name: (*name).to_owned(),
            query: query.join(" "),
        }),
        ["add", ..] => Err(
            "uso: syon music playlist add \"<nombre>\" <canción o enlace de YouTube>".to_owned(),
        ),
        ["remove", name, position] => {
            let position = position
                .parse::<usize>()
                .ok()
                .filter(|position| *position > 0)
                .ok_or_else(|| {
                    format!("posición no válida: {} (un número desde 1)", show(position))
                })?;
            Ok(PlaylistCommand::Remove {
                name: (*name).to_owned(),
                position,
            })
        }
        ["remove", ..] => Err("uso: syon music playlist remove \"<nombre>\" <posición>".to_owned()),
        ["play", name] => Ok(PlaylistCommand::Play {
            name: (*name).to_owned(),
            first: false,
        }),
        ["play", name, "--first"] => Ok(PlaylistCommand::Play {
            name: (*name).to_owned(),
            first: true,
        }),
        ["play", _, extra, ..] => Err(format!("argumento no reconocido: {}", show(extra))),
        ["play"] => {
            Err("falta el nombre: syon music playlist play \"<nombre>\" [--first]".to_owned())
        }
        [other, ..] => Err(format!(
            "acción desconocida: {} (usa list, create, add, remove o play)",
            show(other)
        )),
    }
}

pub(crate) fn parse_overlay(args: &[&str]) -> Result<OverlayCommand, String> {
    match args {
        [] => Err("falta la acción: syon overlay <urls|token --regenerate>".to_owned()),
        ["urls"] => Ok(OverlayCommand::Urls),
        ["urls", extra, ..] => Err(format!("argumento no reconocido: {}", show(extra))),
        ["token", "--regenerate"] => Ok(OverlayCommand::RegenerateToken),
        ["token", ..] => Err(
            "uso: syon overlay token --regenerate (sin la opción no se cambia nada: el token no se muestra)"
                .to_owned(),
        ),
        [other, ..] => Err(format!(
            "acción desconocida: {} (usa urls o token)",
            show(other)
        )),
    }
}

const ADD_USAGE: &str = "uso: syon rewards add <kick|twitch> \"<título>\" <archivo> \
[--volume N] [--scale N] [--pos X,Y|--random] [--duration S]";
const EDIT_USAGE: &str = "uso: syon rewards edit <kick|twitch> \"<título>\" [--media <archivo>] \
[--rename \"<título>\"] [--volume N] [--scale N] [--pos X,Y|--random] [--duration S|--no-duration] \
(hay que indicar al menos un cambio)";
const REMOVE_USAGE: &str = "uso: syon rewards remove <kick|twitch> \"<título>\"";
const AVAILABLE_USAGE: &str = "uso: syon rewards available [kick|twitch]";

pub(crate) fn parse_rewards(args: &[&str]) -> Result<RewardsCommand, String> {
    match args {
        [] => Err("falta la acción: syon rewards <list|add|edit|remove|available>".to_owned()),
        ["list"] => Ok(RewardsCommand::List),
        ["list", extra, ..] => Err(format!("argumento no reconocido: {}", show(extra))),
        ["add", rest @ ..] => parse_add(rest).map(RewardsCommand::Add),
        ["edit", rest @ ..] => parse_edit(rest).map(RewardsCommand::Edit),
        ["remove", platform, title] => Ok(RewardsCommand::Remove {
            platform: parse_platform(platform)?,
            title: (*title).to_owned(),
        }),
        ["remove", ..] => Err(REMOVE_USAGE.to_owned()),
        ["available"] => Ok(RewardsCommand::Available { platform: None }),
        ["available", platform] => Ok(RewardsCommand::Available {
            platform: Some(parse_platform(platform)?),
        }),
        ["available", ..] => Err(AVAILABLE_USAGE.to_owned()),
        [other, ..] => Err(format!(
            "acción desconocida: {} (usa list, add, edit, remove o available)",
            show(other)
        )),
    }
}

fn parse_add(args: &[&str]) -> Result<RewardAdd, String> {
    let mut positional = Vec::new();
    let mut volume = None;
    let mut scale = None;
    let mut position = None;
    let mut duration = None;
    let mut rest = args.iter().copied();
    while let Some(arg) = rest.next() {
        match arg {
            "--volume" => set_once(&mut volume, arg, number(arg, rest.next())?)?,
            "--scale" => set_once(&mut scale, arg, number(arg, rest.next())?)?,
            "--random" => set_position(&mut position, RewardPosition::Random)?,
            "--pos" => set_position(&mut position, coordinates(rest.next())?)?,
            "--duration" => set_duration(&mut duration, rest.next())?,
            option if option.starts_with("--") => {
                return Err(format!("opción desconocida: {}", show(option)));
            }
            value => positional.push(value),
        }
    }
    let [platform, title, media] = positional.as_slice() else {
        return Err(ADD_USAGE.to_owned());
    };
    Ok(RewardAdd {
        platform: parse_platform(platform)?,
        title: (*title).to_owned(),
        media: PathBuf::from(media),
        volume,
        scale,
        position,
        duration,
    })
}

fn parse_edit(args: &[&str]) -> Result<RewardEdit, String> {
    let mut positional = Vec::new();
    let mut volume = None;
    let mut scale = None;
    let mut position = None;
    let mut duration = None;
    let mut no_duration = false;
    let mut media: Option<PathBuf> = None;
    let mut rename: Option<String> = None;
    let mut rest = args.iter().copied();
    while let Some(arg) = rest.next() {
        match arg {
            "--volume" => set_once(&mut volume, arg, number(arg, rest.next())?)?,
            "--scale" => set_once(&mut scale, arg, number(arg, rest.next())?)?,
            "--random" => set_position(&mut position, RewardPosition::Random)?,
            "--pos" => set_position(&mut position, coordinates(rest.next())?)?,
            "--duration" => set_duration(&mut duration, rest.next())?,
            "--no-duration" => no_duration = true,
            "--media" => {
                let value = rest
                    .next()
                    .ok_or_else(|| "falta el valor de --media".to_owned())?;
                if media.replace(PathBuf::from(value)).is_some() {
                    return Err("--media está repetida".to_owned());
                }
            }
            "--rename" => {
                let value = rest
                    .next()
                    .ok_or_else(|| "falta el valor de --rename".to_owned())?;
                if rename.replace(value.to_owned()).is_some() {
                    return Err("--rename está repetida".to_owned());
                }
            }
            option if option.starts_with("--") => {
                return Err(format!("opción desconocida: {}", show(option)));
            }
            value => positional.push(value),
        }
    }
    let [platform, title] = positional.as_slice() else {
        return Err(EDIT_USAGE.to_owned());
    };
    if duration.is_some() && no_duration {
        return Err("--duration y --no-duration no se pueden usar juntas".to_owned());
    }
    let duration = match (duration, no_duration) {
        (Some(duration), _) => DurationChange::Set(duration),
        (None, true) => DurationChange::Clear,
        (None, false) => DurationChange::Keep,
    };
    if rename.is_none()
        && media.is_none()
        && volume.is_none()
        && scale.is_none()
        && position.is_none()
        && duration == DurationChange::Keep
    {
        return Err(EDIT_USAGE.to_owned());
    }
    Ok(RewardEdit {
        platform: parse_platform(platform)?,
        title: (*title).to_owned(),
        rename,
        media,
        volume,
        scale,
        position,
        duration,
    })
}

/// `--duration S`: segundos, mayores que cero.
fn set_duration(slot: &mut Option<Duration>, value: Option<&str>) -> Result<(), String> {
    let seconds = number("--duration", value)?;
    let duration = Duration::try_from_secs_f32(seconds)
        .ok()
        .filter(|d| !d.is_zero())
        .ok_or_else(|| "--duration espera un número de segundos mayor que cero".to_owned())?;
    if slot.replace(duration).is_some() {
        return Err("--duration está repetida".to_owned());
    }
    Ok(())
}

fn set_once(slot: &mut Option<f32>, option: &str, value: f32) -> Result<(), String> {
    if slot.replace(value).is_some() {
        return Err(format!("{option} está repetida"));
    }
    Ok(())
}

fn set_position(slot: &mut Option<RewardPosition>, value: RewardPosition) -> Result<(), String> {
    if slot.replace(value).is_some() {
        return Err("--pos y --random no se pueden repetir ni usar juntos".to_owned());
    }
    Ok(())
}

fn number(option: &str, value: Option<&str>) -> Result<f32, String> {
    let value = value.ok_or_else(|| format!("falta el valor de {option}"))?;
    match value.parse::<f32>() {
        Ok(number) if number.is_finite() => Ok(number),
        _ => Err(format!(
            "el valor de {option} no es un número: {}",
            show(value)
        )),
    }
}

fn coordinates(value: Option<&str>) -> Result<RewardPosition, String> {
    let value = value.ok_or_else(|| "falta el valor de --pos (X,Y)".to_owned())?;
    let invalid = || format!("--pos espera dos enteros, X,Y: {}", show(value));
    let (x, y) = value.split_once(',').ok_or_else(invalid)?;
    Ok(RewardPosition::At {
        x: x.trim().parse().map_err(|_| invalid())?,
        y: y.trim().parse().map_err(|_| invalid())?,
    })
}

fn parse_platform(text: &str) -> Result<Platform, String> {
    match text.to_ascii_lowercase().as_str() {
        "kick" => Ok(Platform::Kick),
        "twitch" => Ok(Platform::Twitch),
        _ => Err(format!(
            "plataforma desconocida: {} (usa kick o twitch)",
            show(text)
        )),
    }
}

/// Texto de la persona para un mensaje de error, sin caracteres de control.
fn show(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sin_argumentos_o_con_run_se_ejecuta() {
        assert_eq!(parse::<_, &str>([]), Ok(Command::Run));
        assert_eq!(parse(["run"]), Ok(Command::Run));
    }

    #[test]
    fn ui_abre_la_interfaz_y_no_admite_argumentos() {
        assert_eq!(parse(["ui"]), Ok(Command::Ui));
        assert!(parse(["ui", "extra"]).is_err());
    }

    #[test]
    fn version_y_ayuda() {
        assert_eq!(parse(["--version"]), Ok(Command::Version));
        assert_eq!(parse(["-V"]), Ok(Command::Version));
        assert_eq!(parse(["--help"]), Ok(Command::Help));
        assert_eq!(parse(["-h"]), Ok(Command::Help));
    }

    #[test]
    fn login_pide_una_plataforma_conocida() {
        assert_eq!(parse(["login", "kick"]), Ok(Command::Login(Platform::Kick)));
        assert_eq!(
            parse(["login", "Twitch"]),
            Ok(Command::Login(Platform::Twitch))
        );
        assert!(parse(["login"]).unwrap_err().contains("falta"));
        assert!(parse(["login", "youtube"]).unwrap_err().contains("youtube"));
    }

    #[test]
    fn music_play_acepta_una_busqueda_o_un_enlace() {
        assert_eq!(
            parse(["music", "play", "queen", "bohemian", "rhapsody"]),
            Ok(Command::Music(MusicCommand::Play(
                "queen bohemian rhapsody".to_owned()
            )))
        );
        assert_eq!(
            parse(["music", "play", "https://youtu.be/dQw4w9WgXcQ"]),
            Ok(Command::Music(MusicCommand::Play(
                "https://youtu.be/dQw4w9WgXcQ".to_owned()
            )))
        );
        assert!(
            parse(["music", "play"])
                .unwrap_err()
                .contains("falta la canción")
        );
        assert!(parse(["music"]).unwrap_err().contains("falta la acción"));
        assert!(
            parse(["music", "queen"])
                .unwrap_err()
                .contains("acción desconocida")
        );
    }

    #[test]
    fn music_playlist_reconoce_cada_accion() {
        let playlist = |args: &[&str]| {
            let mut all = vec!["music", "playlist"];
            all.extend_from_slice(args);
            parse(all)
        };
        let command = |command| Ok(Command::Music(MusicCommand::Playlist(command)));
        assert_eq!(playlist(&["list"]), command(PlaylistCommand::List(None)));
        assert_eq!(
            playlist(&["list", "Mis favoritas"]),
            command(PlaylistCommand::List(Some("Mis favoritas".into())))
        );
        assert_eq!(
            playlist(&["create", "rock"]),
            command(PlaylistCommand::Create("rock".into()))
        );
        assert_eq!(
            playlist(&["add", "rock", "queen", "radio", "gaga"]),
            command(PlaylistCommand::Add {
                name: "rock".into(),
                query: "queen radio gaga".into()
            })
        );
        assert_eq!(
            playlist(&["remove", "rock", "2"]),
            command(PlaylistCommand::Remove {
                name: "rock".into(),
                position: 2
            })
        );
        assert_eq!(
            playlist(&["play", "rock"]),
            command(PlaylistCommand::Play {
                name: "rock".into(),
                first: false
            })
        );
        assert_eq!(
            playlist(&["play", "rock", "--first"]),
            command(PlaylistCommand::Play {
                name: "rock".into(),
                first: true
            })
        );
    }

    #[test]
    fn music_playlist_explica_lo_que_falta_o_sobra() {
        let error = |args: &[&str]| {
            let mut all = vec!["music", "playlist"];
            all.extend_from_slice(args);
            parse(all).unwrap_err()
        };
        assert!(error(&[]).contains("falta la acción"));
        assert!(error(&["create"]).contains("falta el nombre"));
        assert!(error(&["add", "rock"]).starts_with("uso: syon music playlist add"));
        assert!(error(&["remove", "rock", "0"]).contains("posición no válida"));
        assert!(error(&["remove", "rock", "x"]).contains("posición no válida"));
        assert!(error(&["remove", "rock"]).starts_with("uso: syon music playlist remove"));
        assert!(error(&["play", "rock", "--otra"]).contains("argumento no reconocido"));
        assert!(error(&["borrar"]).contains("acción desconocida"));
    }

    #[test]
    fn import_minikick_por_defecto_solo_muestra_la_vista_previa() {
        assert_eq!(
            parse(["import", "minikick", "respaldo.json"]),
            Ok(Command::Import(ImportCommand::Minikick(MinikickImport {
                path: PathBuf::from("respaldo.json"),
                apply: false,
                replace: false,
                only: None,
            })))
        );
    }

    #[test]
    fn import_minikick_acepta_apply_replace_y_only_en_cualquier_orden() {
        assert_eq!(
            parse([
                "import",
                "minikick",
                "--only",
                "Rewards, timers,rewards",
                "a b.json",
                "--apply",
                "--replace"
            ]),
            Ok(Command::Import(ImportCommand::Minikick(MinikickImport {
                path: PathBuf::from("a b.json"),
                apply: true,
                replace: true,
                only: Some(vec![ImportCategory::Rewards, ImportCategory::Timers]),
            })))
        );
    }

    #[test]
    fn import_minikick_explica_lo_que_no_entiende() {
        assert!(parse(["import"]).unwrap_err().contains("falta el origen"));
        assert!(
            parse(["import", "otra"])
                .unwrap_err()
                .contains("solo minikick")
        );
        assert!(
            parse(["import", "minikick"])
                .unwrap_err()
                .contains("uso: syon import")
        );
        assert!(
            parse(["import", "minikick", "a.json", "b.json"])
                .unwrap_err()
                .contains("sobra")
        );
        assert!(
            parse(["import", "minikick", "a.json", "--ya"])
                .unwrap_err()
                .contains("opción desconocida")
        );
        assert!(
            parse(["import", "minikick", "a.json", "--only"])
                .unwrap_err()
                .contains("necesita una lista")
        );
        assert!(
            parse(["import", "minikick", "a.json", "--only", "spam"])
                .unwrap_err()
                .contains("no es una categoría")
        );
        assert!(
            parse([
                "import", "minikick", "a.json", "--only", "rewards", "--only", "timers"
            ])
            .unwrap_err()
            .contains("repetida")
        );
    }

    #[test]
    fn tts_acepta_un_texto_completo() {
        assert_eq!(
            parse(["tts", "hola mundo"]),
            Ok(Command::Tts("hola mundo".to_owned()))
        );
        assert!(parse(["tts"]).unwrap_err().contains("falta el texto"));
    }

    fn add(args: &[&str]) -> Result<RewardAdd, String> {
        let mut all = vec!["rewards", "add"];
        all.extend_from_slice(args);
        match parse(all)? {
            Command::Rewards(RewardsCommand::Add(add)) => Ok(add),
            other => panic!("no es add: {other:?}"),
        }
    }

    #[test]
    fn rewards_list_y_remove() {
        assert_eq!(
            parse(["rewards", "list"]),
            Ok(Command::Rewards(RewardsCommand::List))
        );
        assert_eq!(
            parse(["rewards", "remove", "Twitch", "Baile de la risa"]),
            Ok(Command::Rewards(RewardsCommand::Remove {
                platform: Platform::Twitch,
                title: "Baile de la risa".to_owned()
            }))
        );
        assert!(parse(["rewards"]).unwrap_err().contains("falta la acción"));
        assert!(parse(["rewards", "borrar"]).unwrap_err().contains("borrar"));
        assert!(parse(["rewards", "list", "x"]).is_err());
        assert_eq!(
            parse(["rewards", "available"]),
            Ok(Command::Rewards(RewardsCommand::Available {
                platform: None
            }))
        );
        assert_eq!(
            parse(["rewards", "available", "Twitch"]),
            Ok(Command::Rewards(RewardsCommand::Available {
                platform: Some(Platform::Twitch)
            }))
        );
        assert!(
            parse(["rewards", "available", "youtube"])
                .unwrap_err()
                .contains("youtube")
        );
        assert!(
            parse(["rewards", "available", "kick", "x"])
                .unwrap_err()
                .contains("uso:")
        );
        assert!(
            parse(["rewards", "remove", "kick"])
                .unwrap_err()
                .contains("uso:")
        );
        assert!(parse(["rewards", "remove", "kick", "a", "b"]).is_err());
        assert!(
            parse(["rewards", "remove", "youtube", "a"])
                .unwrap_err()
                .contains("youtube")
        );
    }

    #[test]
    fn rewards_add_con_lo_minimo_y_con_todas_las_opciones() {
        let minimal = add(&["kick", "Baile", "/m/baile.mp4"]).unwrap();
        assert_eq!(
            minimal,
            RewardAdd {
                platform: Platform::Kick,
                title: "Baile".to_owned(),
                media: PathBuf::from("/m/baile.mp4"),
                volume: None,
                scale: None,
                position: None,
                duration: None,
            }
        );
        let full = add(&[
            "--scale", "1.5", "twitch", "Hola", "--volume", "0.25", "a.png", "--pos", "-10, 20",
        ])
        .unwrap();
        assert_eq!(full.platform, Platform::Twitch);
        assert_eq!(full.media, PathBuf::from("a.png"));
        assert_eq!(full.volume, Some(0.25));
        assert_eq!(full.scale, Some(1.5));
        assert_eq!(full.position, Some(RewardPosition::At { x: -10, y: 20 }));
        let random = add(&["kick", "A", "a.png", "--random"]).unwrap();
        assert_eq!(random.position, Some(RewardPosition::Random));
    }

    #[test]
    fn rewards_add_rechaza_lo_mal_formado() {
        for args in [
            &["kick", "A"][..],
            &["kick", "A", "a.png", "sobra"],
            &["kick", "A", "a.png", "--volume"],
            &["kick", "A", "a.png", "--volume", "alto"],
            &["kick", "A", "a.png", "--volume", "NaN"],
            &["kick", "A", "a.png", "--volume", "inf"],
            &["kick", "A", "a.png", "--volume", "1", "--volume", "2"],
            &["kick", "A", "a.png", "--pos"],
            &["kick", "A", "a.png", "--pos", "10"],
            &["kick", "A", "a.png", "--pos", "1,x"],
            &["kick", "A", "a.png", "--pos", "1,2", "--random"],
            &["kick", "A", "a.png", "--random", "--random"],
            &["kick", "A", "a.png", "--duracion", "3"],
            &["youtube", "A", "a.png"],
        ] {
            assert!(add(args).is_err(), "debía fallar: {args:?}");
        }
        assert!(
            add(&["kick", "A", "a.png", "--volume"])
                .unwrap_err()
                .contains("falta el valor")
        );
        assert!(
            add(&["kick", "A", "a.png", "--x\x1b[31m"])
                .unwrap_err()
                .chars()
                .all(|c| !c.is_control())
        );
    }

    #[test]
    fn lo_desconocido_o_sobrante_es_un_error_de_uso() {
        assert!(parse(["volar"]).is_err());
        assert!(parse(["run", "extra"]).is_err());
        assert!(parse(["login", "kick", "extra"]).is_err());
    }

    #[test]
    fn el_error_no_repite_caracteres_de_control() {
        let error = parse(["\x1b[31mrojo"]).unwrap_err();
        assert!(!error.contains('\x1b'), "{error:?}");
    }

    #[test]
    fn overlay_urls_y_token_se_interpretan() {
        assert_eq!(
            parse(["overlay", "urls"]),
            Ok(Command::Overlay(OverlayCommand::Urls))
        );
        assert_eq!(
            parse(["overlay", "token", "--regenerate"]),
            Ok(Command::Overlay(OverlayCommand::RegenerateToken))
        );
    }

    #[test]
    fn overlay_token_exige_regenerate_y_no_acepta_otras_formas() {
        for args in [
            vec!["overlay", "token"],
            vec!["overlay", "token", "--show"],
            vec!["overlay", "token", "--regenerate", "otro"],
        ] {
            let error = parse(args.clone()).unwrap_err();
            assert!(error.contains("--regenerate"), "{args:?}: {error}");
        }
        assert!(parse(["overlay"]).unwrap_err().contains("falta la acción"));
        assert!(parse(["overlay", "x"]).unwrap_err().contains("desconocida"));
        assert!(
            parse(["overlay", "urls", "extra"])
                .unwrap_err()
                .contains("no reconocido")
        );
    }

    #[test]
    fn el_uso_menciona_los_comandos_de_overlay() {
        assert!(USAGE.contains("syon overlay urls"));
        assert!(USAGE.contains("syon overlay token --regenerate"));
    }

    fn edit(args: &[&str]) -> Result<RewardEdit, String> {
        let mut all = vec!["rewards", "edit"];
        all.extend_from_slice(args);
        match parse(all)? {
            Command::Rewards(RewardsCommand::Edit(edit)) => Ok(edit),
            other => panic!("no es edit: {other:?}"),
        }
    }

    #[test]
    fn rewards_add_acepta_la_duracion_de_una_imagen() {
        let with = add(&["kick", "A", "a.png", "--duration", "7.5"]).unwrap();
        assert_eq!(with.duration, Some(Duration::from_millis(7500)));
        for bad in ["0", "-1", "abc", "nan"] {
            assert!(
                add(&["kick", "A", "a.png", "--duration", bad]).is_err(),
                "{bad}"
            );
        }
        assert!(add(&["kick", "A", "a.png", "--duration"]).is_err());
        assert!(
            add(&["kick", "A", "a.png", "--duration", "1", "--duration", "2"])
                .unwrap_err()
                .contains("repetida")
        );
    }

    #[test]
    fn rewards_edit_solo_lleva_lo_que_se_indica() {
        let edit = edit(&["kick", "Baile", "--volume", "0.4"]).unwrap();
        assert_eq!(
            edit,
            RewardEdit {
                platform: Platform::Kick,
                title: "Baile".to_owned(),
                rename: None,
                media: None,
                volume: Some(0.4),
                scale: None,
                position: None,
                duration: DurationChange::Keep,
            }
        );
        let full = super::tests::edit(&[
            "--media",
            "/m/nuevo.mp4",
            "twitch",
            "Risa",
            "--rename",
            "Risa épica",
            "--scale",
            "2",
            "--random",
            "--no-duration",
        ])
        .unwrap();
        assert_eq!(full.platform, Platform::Twitch);
        assert_eq!(full.media, Some(PathBuf::from("/m/nuevo.mp4")));
        assert_eq!(full.rename.as_deref(), Some("Risa épica"));
        assert_eq!(full.scale, Some(2.0));
        assert_eq!(full.position, Some(RewardPosition::Random));
        assert_eq!(full.duration, DurationChange::Clear);
        let set = super::tests::edit(&["kick", "A", "--duration", "3"]).unwrap();
        assert_eq!(set.duration, DurationChange::Set(Duration::from_secs(3)));
    }

    #[test]
    fn rewards_edit_exige_un_cambio_y_rechaza_lo_incoherente() {
        for args in [
            vec!["kick", "A"],
            vec!["kick"],
            vec!["kick", "A", "B", "--volume", "1"],
        ] {
            assert!(
                super::tests::edit(&args).unwrap_err().contains("uso:"),
                "{args:?}"
            );
        }
        for (args, expected) in [
            (vec!["kick", "A", "--media"], "--media"),
            (vec!["kick", "A", "--rename"], "--rename"),
            (
                vec!["kick", "A", "--duration", "1", "--no-duration"],
                "juntas",
            ),
            (
                vec!["kick", "A", "--media", "a", "--media", "b"],
                "repetida",
            ),
            (
                vec!["kick", "A", "--rename", "a", "--rename", "b"],
                "repetida",
            ),
            (vec!["kick", "A", "--volume", "x"], "no es un número"),
            (vec!["kick", "A", "--pos", "1"], "--pos"),
            (vec!["kick", "A", "--random", "--pos", "1,2"], "--pos"),
            (vec!["kick", "A", "--color", "rojo"], "desconocida"),
            (vec!["youtube", "A", "--volume", "1"], "youtube"),
        ] {
            assert!(
                super::tests::edit(&args).unwrap_err().contains(expected),
                "{args:?}"
            );
        }
    }

    #[test]
    fn el_uso_menciona_edit_y_la_duracion() {
        assert!(USAGE.contains("syon rewards edit"));
        assert!(USAGE.contains("--no-duration"));
        assert!(USAGE.contains("[--duration S]"));
        assert!(USAGE.contains("syon rewards available [kick|twitch]"));
        assert!(
            parse(["rewards", "borrar"])
                .unwrap_err()
                .contains("add, edit, remove o available")
        );
    }

    fn webhooks(args: &[&str]) -> Result<WebhooksCommand, String> {
        let mut all = vec!["webhooks"];
        all.extend_from_slice(args);
        match parse(all)? {
            Command::Webhooks(command) => Ok(command),
            other => panic!("no es webhooks: {other:?}"),
        }
    }

    fn webhook_add(args: &[&str]) -> Result<WebhookAdd, String> {
        let mut all = vec!["add"];
        all.extend_from_slice(args);
        match webhooks(&all)? {
            WebhooksCommand::Add(add) => Ok(add),
            other => panic!("no es add: {other:?}"),
        }
    }

    #[test]
    fn webhooks_acciones_simples() {
        assert_eq!(webhooks(&["list"]), Ok(WebhooksCommand::List));
        for (word, expected) in [
            (
                "remove",
                WebhooksCommand::Remove {
                    target: "Casa".to_owned(),
                },
            ),
            (
                "enable",
                WebhooksCommand::Enable {
                    target: "Casa".to_owned(),
                },
            ),
            (
                "disable",
                WebhooksCommand::Disable {
                    target: "Casa".to_owned(),
                },
            ),
            (
                "test",
                WebhooksCommand::Test {
                    target: "Casa".to_owned(),
                },
            ),
        ] {
            assert_eq!(webhooks(&[word, "Casa"]), Ok(expected), "{word}");
            assert!(
                webhooks(&[word])
                    .unwrap_err()
                    .contains("uso: syon webhooks"),
                "{word}"
            );
            assert!(webhooks(&[word, "a", "b"]).is_err(), "{word}");
            assert!(webhooks(&[word, "  "]).is_err(), "{word}");
        }
        assert!(webhooks(&[]).unwrap_err().contains("falta la acción"));
        assert!(webhooks(&["borrar"]).unwrap_err().contains("borrar"));
        assert!(webhooks(&["list", "x"]).is_err());
    }

    #[test]
    fn webhooks_add_con_lo_minimo_y_con_todas_las_opciones() {
        let minimal = webhook_add(&["Casa", "--events", "reward"]).unwrap();
        assert_eq!(
            minimal,
            WebhookAdd {
                name: "Casa".to_owned(),
                format: WebhookFormat::Generic,
                events: vec![WebhookEventType::Reward],
                platforms: vec![WebhookPlatform::Kick, WebhookPlatform::Twitch],
                generate_secret: false,
            }
        );
        let full = webhook_add(&[
            "--generate-secret",
            "--platforms",
            "kick, APP",
            "Casa",
            "--events",
            "chat,Follow,sub_gift",
            "--format",
            "GENERIC",
        ])
        .unwrap();
        assert_eq!(full.name, "Casa");
        assert_eq!(
            full.events,
            [
                WebhookEventType::Chat,
                WebhookEventType::Follow,
                WebhookEventType::SubGift
            ]
        );
        assert_eq!(
            full.platforms,
            [WebhookPlatform::Kick, WebhookPlatform::App]
        );
        assert!(full.generate_secret);
        let discord = webhook_add(&["D", "--events", "reward", "--format", "discord"]).unwrap();
        assert_eq!(discord.format, WebhookFormat::Discord);
    }

    #[test]
    fn webhooks_add_rechaza_lo_mal_formado() {
        for (args, expected) in [
            (&["--events", "reward"][..], "uso: syon webhooks add"),
            (&["Casa"], "falta --events"),
            (&["Casa", "--events"], "--events necesita un valor"),
            (&["Casa", "--events", "raid"], "raid no es válido"),
            (&["Casa", "--events", "test"], "test no es válido"),
            (&["Casa", "--events", "chat,"], "no es válido"),
            (
                &["Casa", "--events", "chat", "--format", "slack"],
                "slack no es válido",
            ),
            (
                &["Casa", "--events", "chat", "--platforms", "youtube"],
                "youtube no es válido",
            ),
            (
                &["Casa", "--events", "chat", "--url", "http://x"],
                "opción desconocida",
            ),
            (
                &["Casa", "Otra", "--events", "chat"],
                "argumento no reconocido",
            ),
            (
                &[
                    "Casa",
                    "--events",
                    "chat",
                    "--format",
                    "discord",
                    "--generate-secret",
                ],
                "no se firman",
            ),
        ] {
            let error = webhook_add(args).unwrap_err();
            assert!(error.contains(expected), "{args:?}: {error}");
        }
    }

    #[test]
    fn la_direccion_no_se_acepta_como_argumento() {
        let error =
            webhook_add(&["Casa", "--events", "chat", "https://example.com/x"]).unwrap_err();
        assert!(error.contains("argumento no reconocido"), "{error}");
        assert!(!USAGE.contains("--url"));
    }
}
