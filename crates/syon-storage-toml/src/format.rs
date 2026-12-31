use serde::{Deserialize, Serialize, de::DeserializeOwned};
use syon_app::{
    BuiltinCommand, BuiltinRule, ChatCommand, ChatSettings, ChatTimer, ChatUserFilter,
    KickSettings, LogLevel, LoggingSettings, MAX_COMMAND_COOLDOWN_SECONDS, MAX_SPEECH_CHARS,
    MinimumChatRole, MusicSettings, OverlaySettings, Settings, SettingsLoad, TtsAudioSettings,
    TtsEngineKind, TtsSettings, TtsSupertonicSettings, TtsVoiceChoice, TwitchSettings, UiSettings,
    YouTubeSettings, check_command, resolve_command_names, validate_timers,
};
use syon_domain::Platform;
use toml::{Table, Value};

mod music;
mod overlay;
mod ui;

use music::MusicSection;
use overlay::OverlaySection;
use ui::UiSection;

/// Forma de escritura de `settings.toml`. Es propia del adaptador: `syon-app` no conoce
/// `serde`, así que el modelo se traduce hacia este tipo al guardar y se lee clave a
/// clave al cargar (ver [`parse`]).
#[derive(Serialize)]
struct SettingsFile {
    schema_version: u32,
    logging: LoggingSection,
    kick: KickSection,
    twitch: TwitchSection,
    youtube: YouTubeSection,
    chat: ChatSection,
    tts: TtsSection,
    overlay: OverlaySection,
    music: MusicSection,
    ui: UiSection,
}

/// Sección `[logging]`.
#[derive(Serialize)]
struct LoggingSection {
    level: LevelName,
    keep_days: u32,
    max_size_mb: u32,
}

/// Sección `[twitch]`: solo indica si la plataforma está activada.
#[derive(Serialize)]
struct TwitchSection {
    enabled: bool,
}

/// Sección `[youtube]`: el directo cuyo chat se lee.
#[derive(Serialize)]
struct YouTubeSection {
    enabled: bool,
    video: String,
}

/// Sección `[kick]`. Los ids opcionales se omiten cuando no están definidos.
#[derive(Serialize)]
struct KickSection {
    enabled: bool,
    channel: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    channel_id: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    chatroom_id: Option<u64>,
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct ChatSection {
    prefix: String,
    commands: Vec<CommandSection>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    timers: Vec<TimerSection>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    builtins: Vec<BuiltinSection>,
    ignored_users: Vec<UserFilterSection>,
    required_phrases: Vec<String>,
    blocked_phrases: Vec<String>,
    duplicate_window_seconds: u64,
    command_cooldown_seconds: u64,
    response_cooldown_seconds: u64,
    platform_interval_seconds: u64,
}

impl Default for ChatSection {
    fn default() -> Self {
        let settings = ChatSettings::default();
        Self {
            prefix: settings.prefix,
            commands: Vec::new(),
            timers: Vec::new(),
            builtins: Vec::new(),
            ignored_users: Vec::new(),
            required_phrases: Vec::new(),
            blocked_phrases: Vec::new(),
            duplicate_window_seconds: settings.duplicate_window_seconds,
            command_cooldown_seconds: settings.command_cooldown_seconds,
            response_cooldown_seconds: settings.response_cooldown_seconds,
            platform_interval_seconds: settings.platform_interval_seconds,
        }
    }
}

/// `[[chat.timers]]`: un mensaje periódico del chat (diseño 031). Sin la sección, la lista queda vacía.
#[derive(Serialize, Deserialize)]
struct TimerSection {
    name: String,
    messages: Vec<String>,
    interval_minutes: u32,
    #[serde(default)]
    min_lines: u32,
    #[serde(default = "both_platforms")]
    platforms: Vec<String>,
    #[serde(default = "enabled_default")]
    enabled: bool,
}

impl From<&ChatTimer> for TimerSection {
    fn from(timer: &ChatTimer) -> Self {
        Self {
            name: timer.name.clone(),
            messages: timer.messages.clone(),
            interval_minutes: timer.interval_minutes,
            min_lines: timer.min_lines,
            platforms: timer.platforms.iter().map(platform_name).collect(),
            enabled: timer.enabled,
        }
    }
}

impl TimerSection {
    fn parse(self) -> Result<ChatTimer, String> {
        let mut platforms = Vec::new();
        for name in &self.platforms {
            let platform = match name.as_str() {
                "kick" => Platform::Kick,
                "twitch" => Platform::Twitch,
                "youtube" => Platform::YouTube,
                _ => {
                    return Err(format!(
                        "chat.timers.{}.platforms: plataforma desconocida {name}",
                        self.name
                    ));
                }
            };
            if !platforms.contains(&platform) {
                platforms.push(platform);
            }
        }
        Ok(ChatTimer {
            name: self.name,
            messages: self.messages,
            interval_minutes: self.interval_minutes,
            min_lines: self.min_lines,
            platforms,
            enabled: self.enabled,
        })
    }
}

fn both_platforms() -> Vec<String> {
    vec!["kick".into(), "twitch".into()]
}

/// `[[chat.builtins]]`: lo cambiado de un comando integrado.
#[derive(Serialize, Deserialize)]
struct BuiltinSection {
    command: String,
    #[serde(default = "enabled_default")]
    enabled: bool,
    #[serde(default)]
    aliases: Vec<String>,
    #[serde(default)]
    allowed_roles: Vec<String>,
    #[serde(default)]
    platforms: Vec<String>,
    #[serde(default)]
    cooldown_seconds: u64,
}

impl BuiltinSection {
    fn new(command: BuiltinCommand, rule: &BuiltinRule) -> Self {
        Self {
            command: command.key().to_owned(),
            enabled: rule.enabled,
            aliases: rule.aliases.clone(),
            allowed_roles: rule
                .allowed_roles
                .iter()
                .map(|role| role_name(*role).to_owned())
                .collect(),
            platforms: rule
                .platforms
                .iter()
                .map(|platform| match platform {
                    Platform::Kick => "kick".to_owned(),
                    Platform::Twitch => "twitch".to_owned(),
                    Platform::YouTube => "youtube".to_owned(),
                })
                .collect(),
            cooldown_seconds: rule.cooldown_seconds,
        }
    }

    fn parse(self, prefix: &str) -> Result<(BuiltinCommand, BuiltinRule), String> {
        let key = self.command;
        let command = BuiltinCommand::from_key(&key)
            .ok_or_else(|| format!("chat.builtins: comando desconocido {key}"))?;
        for alias in &self.aliases {
            check_command(
                prefix,
                alias,
                &[],
                "-",
                &mut std::collections::HashSet::new(),
            )?;
        }
        let allowed_roles = self
            .allowed_roles
            .iter()
            .map(|name| {
                parse_role(name)
                    .ok_or_else(|| format!("chat.builtins.{key}: rol desconocido {name}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let platforms = self
            .platforms
            .iter()
            .map(|name| match name.as_str() {
                "kick" => Ok(Platform::Kick),
                "twitch" => Ok(Platform::Twitch),
                "youtube" => Ok(Platform::YouTube),
                _ => Err(format!(
                    "chat.builtins.{key}: plataforma desconocida {name}"
                )),
            })
            .collect::<Result<Vec<_>, _>>()?;
        if self.cooldown_seconds > MAX_COMMAND_COOLDOWN_SECONDS {
            return Err(format!(
                "chat.builtins.{key}.cooldown_seconds: no puede superar {MAX_COMMAND_COOLDOWN_SECONDS}"
            ));
        }
        Ok((
            command,
            BuiltinRule {
                enabled: self.enabled,
                aliases: self.aliases,
                allowed_roles,
                platforms,
                cooldown_seconds: self.cooldown_seconds,
            },
        ))
    }
}

#[derive(Serialize, Deserialize)]
struct CommandSection {
    name: String,
    #[serde(default)]
    aliases: Vec<String>,
    response: String,
    #[serde(default = "enabled_default")]
    enabled: bool,
    #[serde(default)]
    platforms: Vec<String>,
    /// Forma anterior de `allowed_roles`; solo se lee.
    #[serde(default = "everyone_name", skip_serializing)]
    minimum_role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    allowed_roles: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pattern: Option<String>,
    /// Ausente en los archivos anteriores: se usa `chat.command_cooldown_seconds`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cooldown_seconds: Option<u64>,
}

fn enabled_default() -> bool {
    true
}

fn everyone_name() -> String {
    "everyone".into()
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct UserFilterSection {
    author_id: Option<String>,
    name: Option<String>,
}
/// Traduce el nivel mínimo de los archivos anteriores a la lista de roles que lo alcanzaban.
fn roles_from_minimum(minimum: MinimumChatRole) -> Vec<MinimumChatRole> {
    use MinimumChatRole::{Broadcaster, Everyone, Moderator, Subscriber, Vip};
    match minimum {
        Everyone => Vec::new(),
        Subscriber => vec![Subscriber, Vip, Moderator],
        Vip => vec![Vip, Moderator],
        Moderator => vec![Moderator],
        Broadcaster => vec![Broadcaster],
    }
}

fn parse_role(name: &str) -> Option<MinimumChatRole> {
    match name {
        "everyone" => Some(MinimumChatRole::Everyone),
        "subscriber" => Some(MinimumChatRole::Subscriber),
        "vip" => Some(MinimumChatRole::Vip),
        "moderator" => Some(MinimumChatRole::Moderator),
        "broadcaster" => Some(MinimumChatRole::Broadcaster),
        _ => None,
    }
}

fn role_name(role: MinimumChatRole) -> String {
    match role {
        MinimumChatRole::Everyone => "everyone",
        MinimumChatRole::Subscriber => "subscriber",
        MinimumChatRole::Vip => "vip",
        MinimumChatRole::Moderator => "moderator",
        MinimumChatRole::Broadcaster => "broadcaster",
    }
    .into()
}

impl From<&ChatSettings> for ChatSection {
    fn from(settings: &ChatSettings) -> Self {
        Self {
            prefix: settings.prefix.clone(),
            commands: settings
                .commands
                .iter()
                .map(|command| CommandSection {
                    name: command.name.clone(),
                    aliases: command.aliases.clone(),
                    response: command.response.clone(),
                    enabled: command.enabled,
                    platforms: command
                        .platforms
                        .iter()
                        .map(|p| {
                            match p {
                                Platform::Kick => "kick",
                                Platform::Twitch => "twitch",
                                Platform::YouTube => "youtube",
                            }
                            .to_string()
                        })
                        .collect(),
                    minimum_role: everyone_name(),
                    allowed_roles: Some(
                        command
                            .allowed_roles
                            .iter()
                            .map(|role| role_name(*role))
                            .collect(),
                    ),
                    pattern: command.pattern.clone(),
                    cooldown_seconds: Some(command.cooldown_seconds),
                })
                .collect(),
            timers: settings.timers.iter().map(TimerSection::from).collect(),
            builtins: settings
                .builtins
                .iter()
                .map(|(command, rule)| BuiltinSection::new(*command, rule))
                .collect(),
            ignored_users: settings
                .ignored_users
                .iter()
                .map(|user| UserFilterSection {
                    author_id: user.author_id.clone(),
                    name: user.name.clone(),
                })
                .collect(),
            required_phrases: settings.required_phrases.clone(),
            blocked_phrases: settings.blocked_phrases.clone(),
            duplicate_window_seconds: settings.duplicate_window_seconds,
            command_cooldown_seconds: settings.command_cooldown_seconds,
            response_cooldown_seconds: settings.response_cooldown_seconds,
            platform_interval_seconds: settings.platform_interval_seconds,
        }
    }
}

impl TryFrom<ChatSection> for ChatSettings {
    type Error = String;
    fn try_from(section: ChatSection) -> Result<Self, Self::Error> {
        // El prefijo es siempre `!`: el del archivo se lee, para no invalidar ajustes antiguos, y se descarta.
        let prefix = ChatSettings::default().prefix;
        if section.duplicate_window_seconds == 0 || section.duplicate_window_seconds > 3600 {
            return Err("chat.duplicate_window_seconds: debe estar entre 1 y 3600".into());
        }
        if section.command_cooldown_seconds == 0 || section.command_cooldown_seconds > 3600 {
            return Err("chat.command_cooldown_seconds: debe estar entre 1 y 3600".into());
        }
        if section.response_cooldown_seconds == 0 || section.response_cooldown_seconds > 3600 {
            return Err("chat.response_cooldown_seconds: debe estar entre 1 y 3600".into());
        }
        if section.platform_interval_seconds == 0 || section.platform_interval_seconds > 60 {
            return Err("chat.platform_interval_seconds: debe estar entre 1 y 60".into());
        }
        for (key, phrases) in [
            ("chat.required_phrases", &section.required_phrases),
            ("chat.blocked_phrases", &section.blocked_phrases),
        ] {
            if phrases
                .iter()
                .any(|phrase| phrase.trim().is_empty() || phrase.chars().count() > 200)
            {
                return Err(format!(
                    "{key}: las frases deben tener entre 1 y 200 caracteres"
                ));
            }
        }
        let mut seen = std::collections::HashSet::new();
        let mut commands = Vec::new();
        for command in section.commands {
            check_command(
                &prefix,
                &command.name,
                &command.aliases,
                &command.response,
                &mut seen,
            )?;
            let mut platforms = Vec::new();
            for platform in &command.platforms {
                let parsed = match platform.as_str() {
                    "kick" => Platform::Kick,
                    "twitch" => Platform::Twitch,
                    "youtube" => Platform::YouTube,
                    _ => {
                        return Err(format!(
                            "chat.commands.{}.platforms: plataforma desconocida {platform}",
                            command.name
                        ));
                    }
                };
                if !platforms.contains(&parsed) {
                    platforms.push(parsed);
                }
            }
            let minimum_role = parse_role(&command.minimum_role).ok_or_else(|| {
                format!(
                    "chat.commands.{}.minimum_role: rol desconocido {}",
                    command.name, command.minimum_role
                )
            })?;
            let allowed_roles = match &command.allowed_roles {
                Some(names) => names
                    .iter()
                    .map(|name| {
                        parse_role(name).ok_or_else(|| {
                            format!(
                                "chat.commands.{}.allowed_roles: rol desconocido {name}",
                                command.name
                            )
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()?,
                None => roles_from_minimum(minimum_role),
            };
            let cooldown_seconds = command
                .cooldown_seconds
                .unwrap_or(section.command_cooldown_seconds);
            if cooldown_seconds > MAX_COMMAND_COOLDOWN_SECONDS {
                return Err(format!(
                    "chat.commands.{}.cooldown_seconds: no puede superar {MAX_COMMAND_COOLDOWN_SECONDS}",
                    command.name
                ));
            }
            commands.push(ChatCommand {
                name: command.name,
                aliases: command.aliases,
                response: command.response,
                enabled: command.enabled,
                platforms,
                allowed_roles,
                pattern: command.pattern,
                cooldown_seconds,
            });
        }
        for user in &section.ignored_users {
            if user.author_id.as_deref().unwrap_or_default().is_empty()
                && user.name.as_deref().unwrap_or_default().trim().is_empty()
            {
                return Err("chat.ignored_users: cada filtro necesita author_id o name".into());
            }
        }
        let timers = section
            .timers
            .into_iter()
            .map(TimerSection::parse)
            .collect::<Result<Vec<_>, _>>()?;
        validate_timers(&timers).map_err(|(name, error)| {
            if name.is_empty() {
                format!("chat.timers: {error}")
            } else {
                format!("chat.timers.{name}: {error}")
            }
        })?;
        let builtins = section
            .builtins
            .into_iter()
            .map(|builtin| builtin.parse(&prefix))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            prefix,
            commands,
            timers,
            builtins,
            ignored_users: section
                .ignored_users
                .into_iter()
                .map(|u| ChatUserFilter {
                    author_id: u.author_id,
                    name: u.name,
                })
                .collect(),
            required_phrases: section.required_phrases,
            blocked_phrases: section.blocked_phrases,
            duplicate_window_seconds: section.duplicate_window_seconds,
            command_cooldown_seconds: section.command_cooldown_seconds,
            response_cooldown_seconds: section.response_cooldown_seconds,
            platform_interval_seconds: section.platform_interval_seconds,
        })
    }
}

/// Sección `[tts]`. Ausente o incompleta toma los valores por defecto, que dejan la voz apagada.
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct TtsSection {
    enabled: bool,
    read_chat: bool,
    use_command: bool,
    read_author: bool,
    read_own_messages: bool,
    platforms: Vec<String>,
    min_role: String,
    ignored_users: Vec<UserFilterSection>,
    max_chars: usize,
    queue_size: usize,
    timeout_seconds: u64,
    supertonic: SupertonicSection,
    audio: AudioSection,
    engine: String,
    windows: Option<VoiceChoiceSection>,
    edge: Option<VoiceChoiceSection>,
}

/// Subsecciones `[tts.windows]` y `[tts.edge]`.
#[derive(Serialize, Deserialize)]
struct VoiceChoiceSection {
    #[serde(default)]
    voice: String,
    #[serde(default = "normal_speed")]
    speed: f64,
}

fn normal_speed() -> f64 {
    1.0
}

/// Subsección `[tts.supertonic]`.
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct SupertonicSection {
    voice: u32,
    speed: f64,
    steps: u32,
}

/// Subsección `[tts.audio]`.
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct AudioSection {
    volume: f64,
    output_device: String,
}

impl Default for TtsSection {
    fn default() -> Self {
        Self::from(&TtsSettings::default())
    }
}

impl Default for SupertonicSection {
    fn default() -> Self {
        Self::from(&TtsSupertonicSettings::default())
    }
}

impl Default for AudioSection {
    fn default() -> Self {
        Self::from(&TtsAudioSettings::default())
    }
}

impl From<&TtsSettings> for TtsSection {
    fn from(settings: &TtsSettings) -> Self {
        Self {
            enabled: settings.enabled,
            read_chat: settings.read_chat,
            use_command: settings.use_command,
            read_author: settings.read_author,
            read_own_messages: settings.read_own_messages,
            platforms: settings.platforms.iter().map(platform_name).collect(),
            min_role: role_name(settings.min_role),
            ignored_users: settings
                .ignored_users
                .iter()
                .map(|user| UserFilterSection {
                    author_id: user.author_id.clone(),
                    name: user.name.clone(),
                })
                .collect(),
            max_chars: settings.max_chars,
            queue_size: settings.queue_size,
            timeout_seconds: settings.timeout_seconds,
            supertonic: SupertonicSection::from(&settings.supertonic),
            audio: AudioSection::from(&settings.audio),
            engine: engine_name(settings.engine).to_owned(),
            windows: Some(VoiceChoiceSection::from(&settings.windows)),
            edge: Some(VoiceChoiceSection::from(&settings.edge)),
        }
    }
}

impl From<&TtsSupertonicSettings> for SupertonicSection {
    fn from(settings: &TtsSupertonicSettings) -> Self {
        Self {
            voice: settings.voice,
            speed: f32_to_f64(settings.speed),
            steps: settings.steps,
        }
    }
}

impl From<&TtsVoiceChoice> for VoiceChoiceSection {
    fn from(choice: &TtsVoiceChoice) -> Self {
        Self {
            voice: choice.voice.clone(),
            speed: f32_to_f64(choice.speed),
        }
    }
}

fn engine_name(engine: TtsEngineKind) -> &'static str {
    match engine {
        TtsEngineKind::Supertonic => "supertonic",
        TtsEngineKind::Windows => "windows",
        TtsEngineKind::Edge => "edge",
    }
}

fn voice_choice(
    section: Option<VoiceChoiceSection>,
    default: TtsVoiceChoice,
    name: &str,
) -> Result<TtsVoiceChoice, String> {
    let Some(section) = section else {
        return Ok(default);
    };
    let speed = f64_to_f32(section.speed, 0.5, 2.0)
        .ok_or_else(|| format!("tts.{name}.speed: debe estar entre 0.5 y 2.0"))?;
    Ok(TtsVoiceChoice {
        voice: section.voice,
        speed,
    })
}

impl From<&TtsAudioSettings> for AudioSection {
    fn from(settings: &TtsAudioSettings) -> Self {
        Self {
            volume: f32_to_f64(settings.volume),
            output_device: settings.output_device.clone(),
        }
    }
}

impl TryFrom<TtsSection> for TtsSettings {
    type Error = String;
    fn try_from(section: TtsSection) -> Result<Self, Self::Error> {
        if section.max_chars == 0 || section.max_chars > MAX_SPEECH_CHARS {
            return Err(format!(
                "tts.max_chars: debe estar entre 1 y {MAX_SPEECH_CHARS}"
            ));
        }
        if section.queue_size == 0 || section.queue_size > 100 {
            return Err("tts.queue_size: debe estar entre 1 y 100".into());
        }
        if section.timeout_seconds == 0 || section.timeout_seconds > 300 {
            return Err("tts.timeout_seconds: debe estar entre 1 y 300".into());
        }
        if section.supertonic.voice > TtsSupertonicSettings::MAX_VOICE {
            return Err(format!(
                "tts.supertonic.voice: debe estar entre 0 y {}",
                TtsSupertonicSettings::MAX_VOICE
            ));
        }
        let supertonic_speed = f64_to_f32(section.supertonic.speed, 0.5, 2.0)
            .ok_or("tts.supertonic.speed: debe estar entre 0.5 y 2.0")?;
        if !(TtsSupertonicSettings::MIN_STEPS..=TtsSupertonicSettings::MAX_STEPS)
            .contains(&section.supertonic.steps)
        {
            return Err(format!(
                "tts.supertonic.steps: debe estar entre {} y {}",
                TtsSupertonicSettings::MIN_STEPS,
                TtsSupertonicSettings::MAX_STEPS
            ));
        }
        let volume = f64_to_f32(section.audio.volume, 0.0, 1.0)
            .ok_or("tts.audio.volume: debe estar entre 0.0 y 1.0")?;
        let min_role = parse_role(&section.min_role)
            .ok_or_else(|| format!("tts.min_role: rol desconocido {}", section.min_role))?;
        let platforms = section
            .platforms
            .iter()
            .map(|platform| match platform.as_str() {
                "kick" => Ok(Platform::Kick),
                "twitch" => Ok(Platform::Twitch),
                "youtube" => Ok(Platform::YouTube),
                _ => Err(format!("tts.platforms: plataforma desconocida {platform}")),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let engine = match section.engine.as_str() {
            "supertonic" => TtsEngineKind::Supertonic,
            "windows" => TtsEngineKind::Windows,
            "edge" => TtsEngineKind::Edge,
            other => return Err(format!("tts.engine: motor desconocido {other}")),
        };
        let windows = voice_choice(section.windows, TtsVoiceChoice::windows(), "windows")?;
        let edge = voice_choice(section.edge, TtsVoiceChoice::edge(), "edge")?;
        let mut unique = Vec::new();
        for platform in platforms {
            if !unique.contains(&platform) {
                unique.push(platform);
            }
        }
        for user in &section.ignored_users {
            if user.author_id.as_deref().unwrap_or_default().is_empty()
                && user.name.as_deref().unwrap_or_default().trim().is_empty()
            {
                return Err("tts.ignored_users: cada filtro necesita author_id o name".into());
            }
        }
        Ok(Self {
            enabled: section.enabled,
            read_chat: section.read_chat,
            use_command: section.use_command,
            read_author: section.read_author,
            read_own_messages: section.read_own_messages,
            platforms: unique,
            min_role,
            ignored_users: section
                .ignored_users
                .into_iter()
                .map(|user| ChatUserFilter {
                    author_id: user.author_id,
                    name: user.name,
                })
                .collect(),
            max_chars: section.max_chars,
            queue_size: section.queue_size,
            timeout_seconds: section.timeout_seconds,
            supertonic: TtsSupertonicSettings {
                voice: section.supertonic.voice,
                speed: supertonic_speed,
                steps: section.supertonic.steps,
            },
            audio: TtsAudioSettings {
                volume,
                output_device: section.audio.output_device,
            },
            engine,
            windows,
            edge,
        })
    }
}

/// Convierte un `f32` a `f64` por su forma decimal más corta, para que `1.1` se escriba `1.1` y
/// no `1.100000023841858`.
fn f32_to_f64(value: f32) -> f64 {
    value.to_string().parse().unwrap_or(f64::from(value))
}

/// Convierte a `f32` un valor leído del archivo; `None` si no es finito o está fuera de rango.
fn f64_to_f32(value: f64, min: f32, max: f32) -> Option<f32> {
    let value = value as f32;
    (value.is_finite() && (min..=max).contains(&value)).then_some(value)
}

fn platform_name(platform: &Platform) -> String {
    match platform {
        Platform::Kick => "kick",
        Platform::Twitch => "twitch",
        Platform::YouTube => "youtube",
    }
    .into()
}

/// Nombre del nivel de log tal como se escribe en el archivo.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum LevelName {
    Error,
    Warn,
    Info,
    Debug,
    Trace,
}

impl From<LogLevel> for LevelName {
    fn from(level: LogLevel) -> Self {
        match level {
            LogLevel::Error => Self::Error,
            LogLevel::Warn => Self::Warn,
            LogLevel::Info => Self::Info,
            LogLevel::Debug => Self::Debug,
            LogLevel::Trace => Self::Trace,
        }
    }
}

impl From<LevelName> for LogLevel {
    fn from(name: LevelName) -> Self {
        match name {
            LevelName::Error => Self::Error,
            LevelName::Warn => Self::Warn,
            LevelName::Info => Self::Info,
            LevelName::Debug => Self::Debug,
            LevelName::Trace => Self::Trace,
        }
    }
}

/// Convierte los ajustes al texto TOML que se escribe en disco.
pub(crate) fn render(settings: &Settings) -> Result<String, toml::ser::Error> {
    toml::to_string_pretty(&SettingsFile {
        schema_version: settings.schema_version,
        logging: LoggingSection {
            level: settings.logging.level.into(),
            keep_days: settings.logging.keep_days,
            max_size_mb: settings.logging.max_size_mb,
        },
        kick: KickSection {
            enabled: settings.kick.enabled,
            channel: settings.kick.channel.clone(),
            channel_id: settings.kick.channel_id,
            chatroom_id: settings.kick.chatroom_id,
        },
        twitch: TwitchSection {
            enabled: settings.twitch.enabled,
        },
        youtube: YouTubeSection {
            enabled: settings.youtube.enabled,
            video: settings.youtube.video.clone(),
        },
        chat: ChatSection::from(&settings.chat),
        tts: TtsSection::from(&settings.tts),
        overlay: OverlaySection::from(&settings.overlay),
        music: MusicSection::from(&settings.music),
        ui: UiSection::from(&settings.ui),
    })
}

/// Lee los ajustes de un texto TOML. Las claves ausentes toman su valor por defecto y las
/// desconocidas se ignoran. Se lee clave a clave, en lugar de derivar `Deserialize` sobre
/// todo el archivo, porque así un tipo incorrecto nombra la clave (`logging.level: …`),
/// algo que los errores de `toml` no hacen por sí solos.
///
/// Un valor inválido descarta solo su sección (P18): esa sección usa sus valores por defecto, el
/// resto se conserva y el motivo va en `warnings`. Una sección se lee entera o no se lee: nunca
/// queda a medias. Siguen siendo un error del archivo entero el TOML mal formado y un
/// `schema_version` ilegible, porque sin la versión no se sabe si guardar es seguro (ADR-0019).
pub(crate) fn parse(text: &str) -> Result<SettingsLoad, String> {
    let table: Table = text
        .parse()
        .map_err(|error: toml::de::Error| error.to_string())?;
    let mut settings = Settings::default();
    let mut warnings = Vec::new();
    if let Some(version) = read::<u32>(&table, &["schema_version"])? {
        settings.schema_version = version;
    }
    if let Some(logging) = keep(&mut warnings, "logging", logging_section(&table)) {
        settings.logging = logging;
    }
    if let Some(kick) = keep(&mut warnings, "kick", kick_section(&table)) {
        settings.kick = kick;
    }
    if let Some(twitch) = keep(&mut warnings, "twitch", twitch_section(&table)) {
        settings.twitch = twitch;
    }
    if let Some(youtube) = keep(&mut warnings, "youtube", youtube_section(&table)) {
        settings.youtube = youtube;
    }
    if let Some(chat) = keep(&mut warnings, "chat", chat_section(&table)) {
        settings.chat = chat;
    }
    if let Some(tts) = keep(&mut warnings, "tts", tts_section(&table)) {
        settings.tts = tts;
    }
    if let Some(overlay) = keep(&mut warnings, "overlay", overlay_section(&table)) {
        settings.overlay = overlay;
    }
    if let Some(music) = keep(&mut warnings, "music", music_section(&table)) {
        settings.music = music;
    }
    if let Some(ui) = keep(&mut warnings, "ui", ui_section(&table)) {
        settings.ui = ui;
    }
    let notices = resolve_command_names(&mut settings);
    Ok(SettingsLoad {
        settings,
        warnings,
        notices,
    })
}

/// Devuelve el valor de una sección leída, o `None` y un aviso si era inválida.
fn keep<T>(warnings: &mut Vec<String>, section: &str, result: Result<T, String>) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(detail) => {
            warnings.push(format!(
                "sección [{section}] descartada, se usan sus valores por defecto: {detail}"
            ));
            None
        }
    }
}

fn logging_section(table: &Table) -> Result<LoggingSettings, String> {
    let mut logging = LoggingSettings::default();
    if let Some(level) = read::<LevelName>(table, &["logging", "level"])? {
        logging.level = level.into();
    }
    if let Some(days) = read::<u32>(table, &["logging", "keep_days"])? {
        if !(1..=365).contains(&days) {
            return Err(format!("logging.keep_days: {days} está fuera de 1 a 365"));
        }
        logging.keep_days = days;
    }
    if let Some(size) = read::<u32>(table, &["logging", "max_size_mb"])? {
        if !(4..=1024).contains(&size) {
            return Err(format!(
                "logging.max_size_mb: {size} está fuera de 4 a 1024"
            ));
        }
        logging.max_size_mb = size;
    }
    Ok(logging)
}

fn kick_section(table: &Table) -> Result<KickSettings, String> {
    let mut kick = KickSettings::default();
    if let Some(enabled) = read::<bool>(table, &["kick", "enabled"])? {
        kick.enabled = enabled;
    }
    if let Some(channel) = read::<String>(table, &["kick", "channel"])? {
        kick.channel = channel;
    }
    kick.channel_id = read::<u64>(table, &["kick", "channel_id"])?;
    kick.chatroom_id = read::<u64>(table, &["kick", "chatroom_id"])?;
    Ok(kick)
}

fn twitch_section(table: &Table) -> Result<TwitchSettings, String> {
    let mut twitch = TwitchSettings::default();
    if let Some(enabled) = read::<bool>(table, &["twitch", "enabled"])? {
        twitch.enabled = enabled;
    }
    Ok(twitch)
}

fn youtube_section(table: &Table) -> Result<YouTubeSettings, String> {
    let mut youtube = YouTubeSettings::default();
    if let Some(enabled) = read::<bool>(table, &["youtube", "enabled"])? {
        youtube.enabled = enabled;
    }
    if let Some(video) = read::<String>(table, &["youtube", "video"])? {
        youtube.video = video;
    }
    Ok(youtube)
}

fn chat_section(table: &Table) -> Result<ChatSettings, String> {
    read::<ChatSection>(table, &["chat"])?
        .unwrap_or_default()
        .try_into()
}

fn tts_section(table: &Table) -> Result<TtsSettings, String> {
    read::<TtsSection>(table, &["tts"])?
        .unwrap_or_default()
        .try_into()
}

fn overlay_section(table: &Table) -> Result<OverlaySettings, String> {
    OverlaySettings::try_from(read::<OverlaySection>(table, &["overlay"])?.unwrap_or_default())
}

fn music_section(table: &Table) -> Result<MusicSettings, String> {
    MusicSettings::try_from(read::<MusicSection>(table, &["music"])?.unwrap_or_default())
}

fn ui_section(table: &Table) -> Result<UiSettings, String> {
    UiSection::parse(table)
}

/// Lee solo el `schema_version` de un texto TOML, sin validar el resto. Devuelve `None` si el
/// texto no es TOML o la clave falta o no es un entero, para que quien guarda no se bloquee por
/// un archivo que `load` ya rechaza por su cuenta.
pub(crate) fn schema_version(text: &str) -> Option<u32> {
    let table: Table = text.parse().ok()?;
    read::<u32>(&table, &["schema_version"]).ok().flatten()
}

/// Busca `path` (por ejemplo `["logging", "level"]`) y lo convierte a `T`. Devuelve `None`
/// si la clave no existe; si existe con otro tipo, el error nombra la clave completa.
fn read<T: DeserializeOwned>(table: &Table, path: &[&str]) -> Result<Option<T>, String> {
    let mut current = table;
    let (last, parents) = path
        .split_last()
        .expect("la ruta de una clave no está vacía");
    for (depth, segment) in parents.iter().enumerate() {
        match current.get(*segment) {
            None => return Ok(None),
            Some(Value::Table(inner)) => current = inner,
            Some(other) => {
                let key = path[..=depth].join(".");
                return Err(format!(
                    "{key}: se esperaba una tabla y es {}",
                    other.type_str()
                ));
            }
        }
    }
    match current.get(*last) {
        None => Ok(None),
        Some(value) => value
            .clone()
            .try_into()
            .map(Some)
            .map_err(|error: toml::de::Error| format!("{}: {}", path.join("."), error.message())),
    }
}
