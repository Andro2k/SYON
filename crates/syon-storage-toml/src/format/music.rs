//! Sección `[music]` de `settings.toml`: música de YouTube, límites de la cola y nombres de los comandos.

use serde::{Deserialize, Serialize};
use syon_app::{MusicCommandNames, MusicSettings};

/// Sección `[music]`. Los números se leen como `i64` para que un valor fuera de rango nombre su
/// clave en vez de fallar con un error genérico de tipo. Los escalares van antes que la subtabla.
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub(super) struct MusicSection {
    enabled: bool,
    volume: i64,
    max_queue_size: i64,
    max_user_songs: i64,
    user_cooldown_seconds: i64,
    max_song_duration_minutes: i64,
    max_track_mb: i64,
    persist_queue: bool,
    output_device: String,
    commands: CommandsSection,
}

/// Subsección `[music.commands]`: los nombres, sin el prefijo de `[chat]`.
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct CommandsSection {
    sr: String,
    skip: String,
    song: String,
    pause: String,
    resume: String,
    playlist: String,
    volume: String,
}

impl Default for MusicSection {
    fn default() -> Self {
        Self::from(&MusicSettings::default())
    }
}

impl Default for CommandsSection {
    fn default() -> Self {
        Self::from(&MusicCommandNames::default())
    }
}

impl From<&MusicSettings> for MusicSection {
    fn from(settings: &MusicSettings) -> Self {
        Self {
            enabled: settings.enabled,
            output_device: settings.output_device.clone(),
            volume: i64::from(settings.volume),
            max_queue_size: to_i64(settings.max_queue_size),
            max_user_songs: to_i64(settings.max_user_songs),
            user_cooldown_seconds: to_i64(settings.user_cooldown_seconds),
            max_song_duration_minutes: to_i64(settings.max_song_duration_minutes),
            max_track_mb: to_i64(settings.max_track_mb),
            persist_queue: settings.persist_queue,
            commands: CommandsSection::from(&settings.commands),
        }
    }
}

impl From<&MusicCommandNames> for CommandsSection {
    fn from(names: &MusicCommandNames) -> Self {
        Self {
            sr: names.request.clone(),
            skip: names.skip.clone(),
            song: names.song.clone(),
            pause: names.pause.clone(),
            resume: names.resume.clone(),
            playlist: names.playlist.clone(),
            volume: names.volume.clone(),
        }
    }
}

impl TryFrom<MusicSection> for MusicSettings {
    type Error = String;

    fn try_from(section: MusicSection) -> Result<Self, Self::Error> {
        Ok(Self {
            output_device: section.output_device,
            enabled: section.enabled,
            volume: bounded(section.volume, 0, 100, "music.volume")?,
            max_queue_size: bounded(section.max_queue_size, 1, 500, "music.max_queue_size")?,
            max_user_songs: bounded(section.max_user_songs, 1, 50, "music.max_user_songs")?,
            user_cooldown_seconds: bounded(
                section.user_cooldown_seconds,
                0,
                3_600,
                "music.user_cooldown_seconds",
            )?,
            max_song_duration_minutes: bounded(
                section.max_song_duration_minutes,
                1,
                120,
                "music.max_song_duration_minutes",
            )?,
            max_track_mb: bounded(section.max_track_mb, 1, 256, "music.max_track_mb")?,
            persist_queue: section.persist_queue,
            commands: section.commands.try_into()?,
        })
    }
}

impl TryFrom<CommandsSection> for MusicCommandNames {
    type Error = String;

    fn try_from(section: CommandsSection) -> Result<Self, Self::Error> {
        let commands = [
            ("sr", &section.sr),
            ("skip", &section.skip),
            ("song", &section.song),
            ("pause", &section.pause),
            ("resume", &section.resume),
            ("playlist", &section.playlist),
            ("volume", &section.volume),
        ];
        for (key, name) in commands {
            if name.is_empty() || name.chars().any(char::is_whitespace) {
                return Err(format!(
                    "music.commands.{key}: debe ser una palabra sin espacios"
                ));
            }
        }
        for (index, (key, name)) in commands.iter().enumerate() {
            if let Some((other, _)) = commands[..index]
                .iter()
                .find(|(_, other)| other.to_lowercase() == name.to_lowercase())
            {
                return Err(format!(
                    "music.commands: {other} y {key} no pueden usar el mismo comando"
                ));
            }
        }
        Ok(Self {
            request: section.sr,
            skip: section.skip,
            song: section.song,
            pause: section.pause,
            resume: section.resume,
            playlist: section.playlist,
            volume: section.volume,
        })
    }
}

fn to_i64<T: TryInto<i64>>(value: T) -> i64 {
    value.try_into().unwrap_or(i64::MAX)
}

fn bounded<T: TryFrom<i64>>(value: i64, min: i64, max: i64, key: &str) -> Result<T, String> {
    let message = || format!("{key}: debe estar entre {min} y {max}");
    if !(min..=max).contains(&value) {
        return Err(message());
    }
    T::try_from(value).map_err(|_| message())
}
