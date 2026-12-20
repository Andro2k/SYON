//! Ningún nombre ni alias se repite entre los comandos del usuario y los integrados.

use crate::{BuiltinCommand, Settings};
use std::collections::HashSet;

/// Nombre propio de `command`, o `None` si hoy no se puede invocar y por tanto no ocupa nombre.
pub(crate) fn builtin_name(settings: &Settings, command: BuiltinCommand) -> Option<String> {
    let rule = settings.chat.builtins.get(&command);
    if rule.is_some_and(|rule| !rule.enabled) {
        return None;
    }
    let music = &settings.music.commands;
    let widgets = &settings.overlay.widgets;
    let name = match command {
        BuiltinCommand::Request => &music.request,
        BuiltinCommand::Skip => &music.skip,
        BuiltinCommand::Song => &music.song,
        BuiltinCommand::Pause => &music.pause,
        BuiltinCommand::Resume => &music.resume,
        BuiltinCommand::Playlist => &music.playlist,
        BuiltinCommand::Volume => &music.volume,
        BuiltinCommand::Shoutout => &widgets.shoutout_command,
        BuiltinCommand::Combo => &widgets.combo_command,
        BuiltinCommand::Deaths => &widgets.death_command,
        BuiltinCommand::Score => &widgets.score_command,
        BuiltinCommand::Chatters => &widgets.chatters_command,
        BuiltinCommand::Timer => &widgets.timer_command,
        BuiltinCommand::Stopwatch => &widgets.stopwatch_command,
        BuiltinCommand::Tts => return settings.tts.use_command.then(|| "tts".to_owned()),
        BuiltinCommand::Gif => return Some("gif".to_owned()),
    };
    Some(name.clone())
}

const ALL: [BuiltinCommand; 16] = [
    BuiltinCommand::Request,
    BuiltinCommand::Skip,
    BuiltinCommand::Song,
    BuiltinCommand::Pause,
    BuiltinCommand::Resume,
    BuiltinCommand::Playlist,
    BuiltinCommand::Volume,
    BuiltinCommand::Shoutout,
    BuiltinCommand::Combo,
    BuiltinCommand::Deaths,
    BuiltinCommand::Score,
    BuiltinCommand::Chatters,
    BuiltinCommand::Timer,
    BuiltinCommand::Stopwatch,
    BuiltinCommand::Tts,
    BuiltinCommand::Gif,
];

/// Resuelve los choques de nombres. Los integrados conservan el suyo: a un comando del usuario, o al alias de un
/// integrado, que lo repita se le quita el alias o se le añade un sufijo. Devuelve un aviso por cada cambio.
pub fn resolve_command_names(settings: &mut Settings) -> Vec<String> {
    let mut warnings = Vec::new();
    // Primero todos los nombres propios, para que ningún alias pueda quitarle el suyo a un integrado.
    let mut seen: HashSet<String> = ALL
        .into_iter()
        .filter_map(|command| builtin_name(settings, command))
        .map(|name| name.to_lowercase())
        .collect();

    for command in ALL {
        if builtin_name(settings, command).is_none() {
            continue;
        }
        if let Some(rule) = settings.chat.builtins.get_mut(&command) {
            keep_free(&mut rule.aliases, &mut seen, &mut warnings);
        }
    }
    for command in &mut settings.chat.commands {
        let name = command.name.clone();
        let mut free = name.clone();
        let mut n = 2;
        while !seen.insert(free.to_lowercase()) {
            free = format!("{name}_{n}");
            n += 1;
        }
        if free != name {
            warnings.push(format!(
                "comandos: {name} ya lo usa otro comando; se toma como {free}"
            ));
            command.name = free;
        }
        keep_free(&mut command.aliases, &mut seen, &mut warnings);
    }
    warnings
}

/// Deja en `aliases` solo los que nadie usa todavía.
fn keep_free(aliases: &mut Vec<String>, seen: &mut HashSet<String>, warnings: &mut Vec<String>) {
    aliases.retain(|alias| {
        let free = seen.insert(alias.to_lowercase());
        if !free {
            warnings.push(format!(
                "comandos: el alias {alias} ya lo usa otro comando y se quita"
            ));
        }
        free
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ChatCommand;

    fn custom(name: &str, aliases: &[&str]) -> ChatCommand {
        ChatCommand {
            name: name.into(),
            aliases: aliases.iter().map(|alias| (*alias).to_owned()).collect(),
            response: "hola".into(),
            enabled: true,
            platforms: Vec::new(),
            allowed_roles: Vec::new(),
            pattern: None,
            cooldown_seconds: 0,
        }
    }

    #[test]
    fn los_integrados_conservan_su_nombre() {
        let mut settings = Settings::default();
        settings
            .chat
            .commands
            .push(custom("Song", &["skip", "mio"]));

        assert_eq!(resolve_command_names(&mut settings).len(), 2);
        assert_eq!(settings.chat.commands[0].name, "Song_2");
        assert_eq!(settings.chat.commands[0].aliases, ["mio"]);
        assert!(resolve_command_names(&mut settings).is_empty());
    }
}
