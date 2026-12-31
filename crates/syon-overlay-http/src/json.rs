//! Traducción de [`OverlayEvent`] a los mensajes JSON que reciben las páginas.
//!
//! `syon-app` no conoce `serde`: este módulo es el único que decide la forma de los mensajes. Cada mensaje
//! lleva `type` y, según el caso, el resto de campos; las páginas solo los leen.

use crate::media::MediaRegistry;
use serde_json::{Value, json};
use syon_app::{
    ClockPhase, ClockState, EmoteRef, MediaKind, NowPlaying, OverlayChatLine, OverlayError,
    OverlayEvent, PollState, RewardAlert, RewardPosition, Widget, WidgetEvent, emote_image_url,
};
use syon_domain::{ChatEmote, ChatRoles, Platform};

/// Tema (un WebSocket por tema) al que va un mensaje.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Topic {
    /// Alertas de recompensas.
    Rewards,
    /// Líneas de chat.
    Chat,
    /// Música.
    Music,
    /// Los once widgets.
    Widgets,
}

impl Topic {
    /// Tema nombrado en `?topic=`.
    pub(crate) fn parse(name: &str) -> Option<Self> {
        match name {
            "rewards" => Some(Self::Rewards),
            "chat" => Some(Self::Chat),
            "music" => Some(Self::Music),
            "widgets" => Some(Self::Widgets),
            _ => None,
        }
    }
}

/// Un evento listo para enviar.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Encoded {
    /// Tema al que va.
    pub(crate) topic: Topic,
    /// Clave del último estado que se reenvía a quien se conecta; `None` si el evento es pasajero.
    pub(crate) snapshot_key: Option<String>,
    /// Mensaje JSON.
    pub(crate) json: String,
}

/// Traduce el evento. Una alerta cuyo medio no se puede registrar es un error sin la ruta.
pub(crate) fn encode(event: &OverlayEvent, media: &MediaRegistry) -> Result<Encoded, OverlayError> {
    Ok(match event {
        OverlayEvent::Chat(line) => Encoded {
            topic: Topic::Chat,
            snapshot_key: None,
            json: chat(line).to_string(),
        },
        OverlayEvent::WidgetLook(look) => Encoded {
            topic: Topic::Widgets,
            snapshot_key: Some("look".to_owned()),
            json: json!({
                "type": "widget",
                "widget": "look",
                "data": { "style": look.widget_style.id(), "accent": look.accent.hex() },
            })
            .to_string(),
        },
        OverlayEvent::MusicConfig(settings) => Encoded {
            topic: Topic::Music,
            snapshot_key: Some("music_config".to_owned()),
            json: json!({ "type": "music_config", "layout": settings.layout.id() }).to_string(),
        },
        OverlayEvent::ChatConfig(settings) => Encoded {
            topic: Topic::Chat,
            snapshot_key: Some("chat_config".to_owned()),
            json: json!({
                "type": "config",
                "platforms": settings.platforms.iter().map(|p| match p {
                    Platform::Kick => "kick",
                    Platform::Twitch => "twitch",
                    Platform::YouTube => "youtube",
                }).collect::<Vec<_>>(),
                "commands": !settings.hide_commands,
                "roles": settings.show_roles,
                "platform": settings.show_platform,
                "time": settings.show_time,
                "alerts": settings.show_alerts,
                "duration": settings.duration_seconds,
                "flow": settings.flow.id(),
            })
            .to_string(),
        },
        OverlayEvent::ChatAvatar {
            platform,
            author_id,
            url,
        } => Encoded {
            topic: Topic::Chat,
            snapshot_key: None,
            json: json!({
                "type": "avatar",
                "platform": match platform { Platform::Kick => "kick", Platform::Twitch => "twitch", Platform::YouTube => "youtube" },
                "author_id": author_id,
                "url": url,
            })
            .to_string(),
        },
        OverlayEvent::ChatDeleted {
            platform,
            message_id,
        } => Encoded {
            topic: Topic::Chat,
            snapshot_key: None,
            json: json!({
                "type": "delete",
                "platform": match platform { Platform::Kick => "kick", Platform::Twitch => "twitch", Platform::YouTube => "youtube" },
                "id": message_id,
            })
            .to_string(),
        },
        OverlayEvent::ChatUserRemoved { platform, name } => Encoded {
            topic: Topic::Chat,
            snapshot_key: None,
            json: json!({
                "type": "ban",
                "platform": match platform { Platform::Kick => "kick", Platform::Twitch => "twitch", Platform::YouTube => "youtube" },
                "author": name,
            })
            .to_string(),
        },
        OverlayEvent::ChatNotice {
            platform,
            user,
            gift,
            count,
        } => Encoded {
            topic: Topic::Chat,
            snapshot_key: None,
            json: json!({
                "type": "notice",
                "platform": match platform { Platform::Kick => "kick", Platform::Twitch => "twitch", Platform::YouTube => "youtube" },
                "author": user,
                "gift": gift,
                "count": count,
            })
            .to_string(),
        },
        OverlayEvent::ChatGif { message_id, path } => {
            let id = media.register(path).ok_or_else(|| {
                OverlayError::Failed("el GIF no está disponible".to_owned())
            })?;
            Encoded {
                topic: Topic::Chat,
                snapshot_key: None,
                json: json!({ "type": "gif", "id": message_id, "media": format!("/media/{id}") })
                    .to_string(),
            }
        }
        OverlayEvent::Reward(alert) => Encoded {
            topic: Topic::Rewards,
            snapshot_key: None,
            json: reward(alert, media)?.to_string(),
        },
        OverlayEvent::Music(playing) => Encoded {
            topic: Topic::Music,
            snapshot_key: Some("music".to_owned()),
            json: json!({ "type": "music", "now_playing": playing.as_ref().map(now_playing) })
                .to_string(),
        },
        OverlayEvent::Widget(widget) => {
            let (name, data, keep) = widget_data(widget);
            Encoded {
                topic: Topic::Widgets,
                snapshot_key: keep.then(|| match widget {
                    WidgetEvent::Visibility { widget, .. } => {
                        format!("visibility:{}", widget.slug())
                    }
                    _ => name.to_owned(),
                }),
                json: json!({ "type": "widget", "widget": name, "data": data }).to_string(),
            }
        }
    })
}

fn chat(line: &OverlayChatLine) -> Value {
    json!({
        "id": line.message_id,
        "author_id": line.author_id,
        "type": "chat",
        "platform": platform(line.platform),
        "author": line.author,
        "color": line.color.as_deref().filter(|c| is_color(c)),
        "roles": roles(line.roles),
        "text": line.text,
        "emotes": line.emotes.iter().map(|e| chat_emote(line.platform, e)).collect::<Vec<_>>(),
        "is_command": line.is_command,
    })
}

fn chat_emote(platform_of: Platform, emote: &ChatEmote) -> Value {
    json!({
        "id": emote.id,
        "text": emote.text,
        "start": emote.start,
        "end": emote.end,
        "url": emote_image_url(platform_of, &emote.id),
    })
}

fn reward(alert: &RewardAlert, media: &MediaRegistry) -> Result<Value, OverlayError> {
    let id = media.register(&alert.media).ok_or_else(|| {
        OverlayError::Failed("el medio de la recompensa no está disponible".to_owned())
    })?;
    let position = match alert.display.position {
        RewardPosition::At { x, y } => json!({ "x": x, "y": y }),
        RewardPosition::Random => json!("random"),
    };
    Ok(json!({
        "type": "reward",
        "title": alert.title,
        "media": format!("/media/{id}"),
        "kind": match alert.kind {
            MediaKind::Image => "image",
            MediaKind::Video => "video",
            MediaKind::Audio => "audio",
        },
        "volume": alert.display.volume,
        "scale": alert.display.scale,
        "position": position,
        "duration_ms": alert.display.duration.map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX)),
    }))
}

fn now_playing(playing: &NowPlaying) -> Value {
    json!({
        "title": playing.title,
        "artist": playing.artist,
        "thumbnail": playing.thumbnail,
        "duration_ms": playing.duration_ms,
        "position_ms": playing.position_ms,
        "paused": playing.paused,
        "requester": playing.requester,
    })
}

/// Nombre del widget, sus datos y si su último estado se reenvía a quien se conecta después.
fn widget_data(event: &WidgetEvent) -> (&'static str, Value, bool) {
    match event {
        WidgetEvent::Shoutout(s) => (
            "shoutout",
            json!({ "channel": s.channel, "avatar": s.avatar, "link": s.link }),
            false,
        ),
        WidgetEvent::EmoteCombo(combo) => (
            "emote_combo",
            json!({ "emote": emote_ref(&combo.emote), "count": combo.count }),
            false,
        ),
        WidgetEvent::Poll(poll) => ("poll", json!(poll.as_ref().map(poll_state)), true),
        WidgetEvent::DeathCounter(d) => ("deaths", json!({ "count": d.count }), true),
        WidgetEvent::Score(s) => ("score", json!({ "wins": s.wins, "losses": s.losses }), true),
        WidgetEvent::Pinned(pinned) => (
            "pinned",
            json!(
                pinned
                    .as_ref()
                    .map(|p| json!({ "author": p.author.name, "text": p.text }))
            ),
            true,
        ),
        WidgetEvent::Chatters(top) => (
            "chatters",
            json!({
                "total": top.total,
                "entries": top.entries.iter().map(|e| json!({
                    "name": e.name,
                    "count": e.count,
                    "color": e.color.as_deref().filter(|c| is_color(c)),
                    "roles": roles(e.roles),
                })).collect::<Vec<_>>(),
            }),
            true,
        ),
        WidgetEvent::Timer(clock) => ("timer", clock_state(clock), true),
        WidgetEvent::Stopwatch(clock) => ("stopwatch", clock_state(clock), true),
        WidgetEvent::EmoteBurst(burst) => (
            "emote_burst",
            json!({
                "particles": burst.particles,
                "emotes": burst.emotes.iter().map(emote_ref).collect::<Vec<_>>(),
            }),
            false,
        ),
        WidgetEvent::Visibility { widget, visible } => (
            "visibility",
            json!({ "widget": widget.slug(), "visible": visible }),
            true,
        ),
    }
}

fn poll_state(poll: &PollState) -> Value {
    json!({
        "title": poll.title,
        "options": poll.options.iter().map(|o| json!({ "label": o.label, "votes": o.votes })).collect::<Vec<_>>(),
        "ends_at_ms": poll.ends_at_ms,
        "finished": poll.finished,
    })
}

fn clock_state(clock: &ClockState) -> Value {
    json!({
        "phase": match clock.phase {
            ClockPhase::Idle => "idle",
            ClockPhase::Running => "running",
            ClockPhase::Paused => "paused",
            ClockPhase::Finished => "finished",
        },
        "duration_ms": clock.duration_ms,
        "started_at_ms": clock.started_at_ms,
        "ends_at_ms": clock.ends_at_ms,
        "frozen_ms": clock.frozen_ms,
    })
}

fn emote_ref(emote: &EmoteRef) -> Value {
    json!({
        "platform": platform(emote.platform),
        "id": emote.id,
        "name": emote.name,
        "url": emote_image_url(emote.platform, &emote.id),
    })
}

fn platform(platform: Platform) -> &'static str {
    match platform {
        Platform::Kick => "kick",
        Platform::Twitch => "twitch",
        Platform::YouTube => "youtube",
    }
}

fn roles(roles: ChatRoles) -> Vec<&'static str> {
    [
        (roles.broadcaster, "broadcaster"),
        (roles.moderator, "moderator"),
        (roles.vip, "vip"),
        (roles.subscriber, "subscriber"),
    ]
    .into_iter()
    .filter_map(|(on, name)| on.then_some(name))
    .collect()
}

/// `#rrggbb`: lo único que llega a un estilo de la página.
fn is_color(color: &str) -> bool {
    color
        .strip_prefix('#')
        .is_some_and(|d| d.len() == 6 && d.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Widgets que tienen página propia, para validar `/widgets/<slug>`.
pub(crate) fn widget_from_slug(slug: &str) -> Option<Widget> {
    Widget::ALL.into_iter().find(|w| w.slug() == slug)
}
