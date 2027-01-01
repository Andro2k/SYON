//! Sección `[overlay]` de `settings.toml`: servidor, chat, apariencia, widgets y explosión de emotes.

use super::{UserFilterSection, parse_role, platform_name, role_name};
use serde::{Deserialize, Serialize};
use syon_app::{
    ChatUserFilter, OverlayAccent, OverlayAppearanceSettings, OverlayChatFlow, OverlayChatSettings,
    OverlayChattersSettings, OverlayComboSettings, OverlayExplosionSettings, OverlayMusicLayout,
    OverlayMusicSettings, OverlaySettings, OverlayTheme, OverlayWidgetStyle,
    OverlayWidgetsSettings, Widget,
};
use syon_domain::Platform;

/// Sección `[overlay]`. Los números se leen como `i64` para que un valor fuera de rango nombre su
/// clave en vez de fallar con un error genérico de tipo. Los escalares van antes que las subtablas.
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub(super) struct OverlaySection {
    enabled: bool,
    port: i64,
    chat: ChatSection,
    music: MusicSection,
    appearance: AppearanceSection,
    /// Sin el `widgets` del valor por defecto del contenedor, que ya traería la explosión y taparía el sitio
    /// anterior cuando no hay tabla `[overlay.widgets]`.
    #[serde(default)]
    widgets: WidgetsSection,
    /// Sitio anterior de `[overlay.widgets.emote_explosion]`: se lee, pero ya no se escribe.
    #[serde(skip_serializing)]
    emote_explosion: Option<ExplosionSection>,
}

/// Subsección `[overlay.chat]`.
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct ChatSection {
    platforms: Vec<String>,
    hide_commands: bool,
    show_roles: bool,
    show_platform: bool,
    show_time: bool,
    show_alerts: bool,
    duration_seconds: i64,
    flow: String,
}

/// Subsección `[overlay.music]`.
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct MusicSection {
    layout: String,
}

impl Default for MusicSection {
    fn default() -> Self {
        Self::from(&OverlayMusicSettings::default())
    }
}

impl From<&OverlayMusicSettings> for MusicSection {
    fn from(settings: &OverlayMusicSettings) -> Self {
        Self {
            layout: settings.layout.id().to_owned(),
        }
    }
}

/// Subsección `[overlay.appearance]`.
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct AppearanceSection {
    theme: String,
    size: i64,
    widget_style: String,
    accent: String,
}

/// Subsección `[overlay.widgets]`.
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct WidgetsSection {
    shoutout_enabled: bool,
    emote_combo_enabled: bool,
    poll_enabled: bool,
    death_enabled: bool,
    score_enabled: bool,
    pinned_enabled: bool,
    chatters_enabled: bool,
    clock_enabled: bool,
    timer_enabled: bool,
    stopwatch_enabled: bool,
    emote_explosion_enabled: bool,
    shoutout_command: String,
    shoutout_response: String,
    combo_command: String,
    death_command: String,
    score_command: String,
    chatters_command: String,
    timer_command: String,
    stopwatch_command: String,
    minimum_role: String,
    emote_combo: ComboSection,
    chatters: ChattersSection,
    /// Sin el valor por defecto del contenedor, para distinguir que falta y leer el sitio anterior.
    #[serde(default)]
    emote_explosion: Option<ExplosionSection>,
}

/// Subsección `[overlay.widgets.emote_combo]`.
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct ComboSection {
    min_combo: i64,
    timeout_seconds: i64,
}

/// Subsección `[overlay.widgets.chatters]`.
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct ChattersSection {
    top_count: i64,
    retained_days: i64,
    include_commands: bool,
    bot_users: Vec<UserFilterSection>,
}

/// Subsección `[overlay.widgets.emote_explosion]`.
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct ExplosionSection {
    min_emotes: i64,
    particles: i64,
    platforms: Vec<String>,
}

impl Default for OverlaySection {
    fn default() -> Self {
        Self::from(&OverlaySettings::default())
    }
}

impl Default for ChatSection {
    fn default() -> Self {
        Self::from(&OverlayChatSettings::default())
    }
}

impl Default for AppearanceSection {
    fn default() -> Self {
        Self::from(&OverlayAppearanceSettings::default())
    }
}

impl Default for WidgetsSection {
    fn default() -> Self {
        Self::from(&OverlayWidgetsSettings::default())
    }
}

impl Default for ComboSection {
    fn default() -> Self {
        Self::from(&OverlayComboSettings::default())
    }
}

impl Default for ChattersSection {
    fn default() -> Self {
        Self::from(&OverlayChattersSettings::default())
    }
}

impl Default for ExplosionSection {
    fn default() -> Self {
        Self::from(&OverlayExplosionSettings::default())
    }
}

impl From<&OverlaySettings> for OverlaySection {
    fn from(settings: &OverlaySettings) -> Self {
        Self {
            enabled: settings.enabled,
            port: i64::from(settings.port),
            chat: ChatSection::from(&settings.chat),
            music: MusicSection::from(&settings.music),
            appearance: AppearanceSection::from(&settings.appearance),
            widgets: WidgetsSection {
                emote_explosion: Some(ExplosionSection::from(&settings.emote_explosion)),
                ..WidgetsSection::from(&settings.widgets)
            },
            emote_explosion: None,
        }
    }
}

impl From<&OverlayChatSettings> for ChatSection {
    fn from(settings: &OverlayChatSettings) -> Self {
        Self {
            platforms: settings.platforms.iter().map(platform_name).collect(),
            hide_commands: settings.hide_commands,
            show_roles: settings.show_roles,
            show_platform: settings.show_platform,
            show_time: settings.show_time,
            show_alerts: settings.show_alerts,
            duration_seconds: i64::from(settings.duration_seconds),
            flow: settings.flow.id().to_owned(),
        }
    }
}

impl From<&OverlayAppearanceSettings> for AppearanceSection {
    fn from(settings: &OverlayAppearanceSettings) -> Self {
        Self {
            theme: theme_name(settings.theme).into(),
            size: i64::from(settings.size),
            widget_style: settings.widget_style.id().into(),
            accent: settings.accent.id().into(),
        }
    }
}

impl From<&OverlayWidgetsSettings> for WidgetsSection {
    fn from(settings: &OverlayWidgetsSettings) -> Self {
        let on = |widget| settings.is_enabled(widget);
        Self {
            shoutout_enabled: on(Widget::Shoutout),
            emote_combo_enabled: on(Widget::EmoteCombo),
            poll_enabled: on(Widget::Poll),
            death_enabled: on(Widget::Deaths),
            score_enabled: on(Widget::Score),
            pinned_enabled: on(Widget::Pinned),
            chatters_enabled: on(Widget::Chatters),
            clock_enabled: on(Widget::Clock),
            timer_enabled: on(Widget::Timer),
            stopwatch_enabled: on(Widget::Stopwatch),
            emote_explosion_enabled: on(Widget::EmoteExplosion),
            shoutout_command: settings.shoutout_command.clone(),
            shoutout_response: settings.shoutout_response.clone(),
            combo_command: settings.combo_command.clone(),
            death_command: settings.death_command.clone(),
            score_command: settings.score_command.clone(),
            chatters_command: settings.chatters_command.clone(),
            timer_command: settings.timer_command.clone(),
            stopwatch_command: settings.stopwatch_command.clone(),
            minimum_role: role_name(settings.minimum_role),
            emote_combo: ComboSection::from(&settings.combo),
            chatters: ChattersSection::from(&settings.chatters),
            emote_explosion: None,
        }
    }
}

impl From<&OverlayComboSettings> for ComboSection {
    fn from(settings: &OverlayComboSettings) -> Self {
        Self {
            min_combo: i64::from(settings.min_combo),
            timeout_seconds: i64::try_from(settings.timeout_seconds).unwrap_or(i64::MAX),
        }
    }
}

impl From<&OverlayChattersSettings> for ChattersSection {
    fn from(settings: &OverlayChattersSettings) -> Self {
        Self {
            top_count: i64::try_from(settings.top_count).unwrap_or(i64::MAX),
            retained_days: i64::from(settings.retained_days),
            include_commands: settings.include_commands,
            bot_users: settings
                .bot_users
                .iter()
                .map(|user| UserFilterSection {
                    author_id: user.author_id.clone(),
                    name: user.name.clone(),
                })
                .collect(),
        }
    }
}

impl From<&OverlayExplosionSettings> for ExplosionSection {
    fn from(settings: &OverlayExplosionSettings) -> Self {
        Self {
            min_emotes: i64::from(settings.min_emotes),
            particles: i64::from(settings.particles),
            platforms: settings.platforms.iter().map(platform_name).collect(),
        }
    }
}

impl TryFrom<OverlaySection> for OverlaySettings {
    type Error = String;

    fn try_from(mut section: OverlaySection) -> Result<Self, Self::Error> {
        let explosion = section
            .widgets
            .emote_explosion
            .take()
            .or(section.emote_explosion.take())
            .unwrap_or_default();
        Ok(Self {
            enabled: section.enabled,
            port: bounded(section.port, 1, 65_535, "overlay.port")?,
            chat: OverlayChatSettings {
                platforms: platforms(&section.chat.platforms, "overlay.chat.platforms")?,
                hide_commands: section.chat.hide_commands,
                show_roles: section.chat.show_roles,
                show_platform: section.chat.show_platform,
                show_time: section.chat.show_time,
                show_alerts: section.chat.show_alerts,
                duration_seconds: u32::try_from(section.chat.duration_seconds)
                    .ok()
                    .filter(|seconds| *seconds <= 600)
                    .ok_or("overlay.chat.duration_seconds: debe estar entre 0 y 600")?,
                flow: match section.chat.flow.as_str() {
                    "up" => OverlayChatFlow::Up,
                    "down" => OverlayChatFlow::Down,
                    "row" => OverlayChatFlow::Row,
                    other => {
                        return Err(format!("overlay.chat.flow: dirección desconocida {other}"));
                    }
                },
            },
            music: OverlayMusicSettings {
                layout: OverlayMusicLayout::ALL
                    .into_iter()
                    .find(|layout| layout.id() == section.music.layout)
                    .ok_or_else(|| {
                        format!(
                            "overlay.music.layout: tamaño desconocido {}",
                            section.music.layout
                        )
                    })?,
            },
            appearance: OverlayAppearanceSettings {
                theme: parse_theme(&section.appearance.theme).ok_or_else(|| {
                    format!(
                        "overlay.appearance.theme: tema desconocido {}",
                        section.appearance.theme
                    )
                })?,
                size: bounded(section.appearance.size, 25, 200, "overlay.appearance.size")?,
                widget_style: OverlayWidgetStyle::ALL
                    .into_iter()
                    .find(|style| style.id() == section.appearance.widget_style)
                    .ok_or_else(|| {
                        format!(
                            "overlay.appearance.widget_style: estilo desconocido {}",
                            section.appearance.widget_style
                        )
                    })?,
                accent: OverlayAccent::ALL
                    .into_iter()
                    .find(|accent| accent.id() == section.appearance.accent)
                    .ok_or_else(|| {
                        format!(
                            "overlay.appearance.accent: color desconocido {}",
                            section.appearance.accent
                        )
                    })?,
            },
            widgets: section.widgets.try_into()?,
            emote_explosion: OverlayExplosionSettings {
                min_emotes: bounded(
                    explosion.min_emotes,
                    1,
                    20,
                    "overlay.widgets.emote_explosion.min_emotes",
                )?,
                particles: bounded(
                    explosion.particles,
                    1,
                    100,
                    "overlay.widgets.emote_explosion.particles",
                )?,
                platforms: platforms(
                    &explosion.platforms,
                    "overlay.widgets.emote_explosion.platforms",
                )?,
            },
        })
    }
}

impl TryFrom<WidgetsSection> for OverlayWidgetsSettings {
    type Error = String;

    fn try_from(section: WidgetsSection) -> Result<Self, Self::Error> {
        let flags = [
            (Widget::Shoutout, section.shoutout_enabled),
            (Widget::EmoteCombo, section.emote_combo_enabled),
            (Widget::Poll, section.poll_enabled),
            (Widget::Deaths, section.death_enabled),
            (Widget::Score, section.score_enabled),
            (Widget::Pinned, section.pinned_enabled),
            (Widget::Chatters, section.chatters_enabled),
            (Widget::Clock, section.clock_enabled),
            (Widget::Timer, section.timer_enabled),
            (Widget::Stopwatch, section.stopwatch_enabled),
            (Widget::EmoteExplosion, section.emote_explosion_enabled),
        ];
        let enabled = Widget::ALL
            .into_iter()
            .filter(|widget| flags.iter().any(|(w, on)| w == widget && *on))
            .collect();

        let commands = [
            ("shoutout_command", &section.shoutout_command),
            ("combo_command", &section.combo_command),
            ("death_command", &section.death_command),
            ("score_command", &section.score_command),
            ("chatters_command", &section.chatters_command),
            ("timer_command", &section.timer_command),
            ("stopwatch_command", &section.stopwatch_command),
        ];
        for (key, name) in commands {
            if name.is_empty() || name.chars().any(char::is_whitespace) {
                return Err(format!(
                    "overlay.widgets.{key}: debe ser una palabra sin espacios"
                ));
            }
        }
        for (index, (key, name)) in commands.iter().enumerate() {
            if let Some((other, _)) = commands[..index]
                .iter()
                .find(|(_, other)| other.to_lowercase() == name.to_lowercase())
            {
                return Err(format!(
                    "overlay.widgets: {other} y {key} no pueden usar el mismo comando"
                ));
            }
        }
        let minimum_role = parse_role(&section.minimum_role).ok_or_else(|| {
            format!(
                "overlay.widgets.minimum_role: rol desconocido {}",
                section.minimum_role
            )
        })?;
        let combo = OverlayComboSettings {
            min_combo: bounded(
                section.emote_combo.min_combo,
                2,
                100,
                "overlay.widgets.emote_combo.min_combo",
            )?,
            timeout_seconds: bounded(
                section.emote_combo.timeout_seconds,
                1,
                60,
                "overlay.widgets.emote_combo.timeout_seconds",
            )?,
        };
        let chatters = section.chatters.try_into()?;
        Ok(Self {
            enabled,
            shoutout_command: section.shoutout_command,
            shoutout_response: section.shoutout_response,
            combo_command: section.combo_command,
            death_command: section.death_command,
            score_command: section.score_command,
            chatters_command: section.chatters_command,
            timer_command: section.timer_command,
            stopwatch_command: section.stopwatch_command,
            minimum_role,
            combo,
            chatters,
        })
    }
}

impl TryFrom<ChattersSection> for OverlayChattersSettings {
    type Error = String;

    fn try_from(section: ChattersSection) -> Result<Self, Self::Error> {
        let top_count = bounded(
            section.top_count,
            1,
            20,
            "overlay.widgets.chatters.top_count",
        )?;
        let retained_days = bounded(
            section.retained_days,
            1,
            7,
            "overlay.widgets.chatters.retained_days",
        )?;
        for user in &section.bot_users {
            if user.author_id.as_deref().unwrap_or_default().is_empty()
                && user.name.as_deref().unwrap_or_default().trim().is_empty()
            {
                return Err(
                    "overlay.widgets.chatters.bot_users: cada filtro necesita author_id o name"
                        .into(),
                );
            }
        }
        Ok(Self {
            top_count,
            retained_days,
            include_commands: section.include_commands,
            bot_users: section
                .bot_users
                .into_iter()
                .map(|user| ChatUserFilter {
                    author_id: user.author_id,
                    name: user.name,
                })
                .collect(),
        })
    }
}

/// Convierte `value` si está en `min..=max`; si no, el error nombra la clave y el intervalo.
fn bounded<T: TryFrom<i64>>(value: i64, min: i64, max: i64, key: &str) -> Result<T, String> {
    let message = || format!("{key}: debe estar entre {min} y {max}");
    if !(min..=max).contains(&value) {
        return Err(message());
    }
    T::try_from(value).map_err(|_| message())
}

/// Lista de plataformas sin repetidas. No puede estar vacía ni nombrar una desconocida.
fn platforms(values: &[String], key: &str) -> Result<Vec<Platform>, String> {
    if values.is_empty() {
        return Err(format!("{key}: debe indicar al menos una plataforma"));
    }
    let mut unique = Vec::new();
    for value in values {
        let platform = match value.as_str() {
            "kick" => Platform::Kick,
            "twitch" => Platform::Twitch,
            "youtube" => Platform::YouTube,
            _ => return Err(format!("{key}: plataforma desconocida {value}")),
        };
        if !unique.contains(&platform) {
            unique.push(platform);
        }
    }
    Ok(unique)
}

fn theme_name(theme: OverlayTheme) -> &'static str {
    match theme {
        OverlayTheme::Dark => "dark",
        OverlayTheme::Light => "light",
        OverlayTheme::Minimal => "minimal",
    }
}

fn parse_theme(name: &str) -> Option<OverlayTheme> {
    match name {
        "dark" => Some(OverlayTheme::Dark),
        "light" => Some(OverlayTheme::Light),
        "minimal" => Some(OverlayTheme::Minimal),
        _ => None,
    }
}
