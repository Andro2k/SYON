//! Reglas de los comandos integrados, comunes a la música, los widgets, la voz y `!gif`.

use crate::commands::{allows, authorized};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use syon_app::{BuiltinCommand, ChatSettings, MinimumChatRole};
use syon_domain::{ChatMessage, Platform};

/// Si `invoked` es `name`, el nombre propio de `command`, o uno de sus alias.
pub(crate) fn invokes(
    chat: &ChatSettings,
    command: BuiltinCommand,
    name: &str,
    invoked: &str,
) -> bool {
    name.eq_ignore_ascii_case(invoked)
        || chat.builtins.get(&command).is_some_and(|rule| {
            rule.aliases
                .iter()
                .any(|alias| alias.eq_ignore_ascii_case(invoked))
        })
}

/// Si el autor puede usar `command`: decide su regla o, sin ella, `default_role`. El streamer no depende del rol.
pub(crate) fn permits(
    chat: &ChatSettings,
    command: BuiltinCommand,
    platform: Platform,
    message: &ChatMessage,
    default_role: MinimumChatRole,
) -> bool {
    let own = message.is_self == Some(true);
    match chat.builtins.get(&command) {
        Some(rule) => {
            rule.enabled
                && (rule.platforms.is_empty() || rule.platforms.contains(&platform))
                && (own || allows(&rule.allowed_roles, message.roles))
        }
        None => own || authorized(default_role, message.roles),
    }
}

/// Esperas por usuario que fijan las reglas.
#[derive(Default)]
pub(crate) struct BuiltinCooldowns {
    until: HashMap<(Platform, String, BuiltinCommand), Instant>,
}

impl BuiltinCooldowns {
    /// Admite el uso y empieza la espera; `false` si el usuario todavía está en ella.
    pub(crate) fn admit(
        &mut self,
        chat: &ChatSettings,
        command: BuiltinCommand,
        platform: Platform,
        user: &str,
        now: Instant,
    ) -> bool {
        let seconds = chat
            .builtins
            .get(&command)
            .map_or(0, |rule| rule.cooldown_seconds);
        self.until.retain(|_, until| *until > now);
        if seconds == 0 {
            return true;
        }
        let key = (platform, user.to_owned(), command);
        if self.until.contains_key(&key) {
            return false;
        }
        self.until.insert(key, now + Duration::from_secs(seconds));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use syon_app::BuiltinRule;

    #[test]
    fn la_espera_de_una_regla_es_por_usuario() {
        let mut chat = ChatSettings::default();
        let gif = BuiltinCommand::Gif;
        chat.builtins.insert(
            gif,
            BuiltinRule {
                enabled: true,
                aliases: vec!["meme".into()],
                allowed_roles: Vec::new(),
                platforms: Vec::new(),
                cooldown_seconds: 10,
            },
        );
        assert!(invokes(&chat, gif, "gif", "MEME"));
        let mut cooldowns = BuiltinCooldowns::default();
        let now = Instant::now();
        assert!(cooldowns.admit(&chat, gif, Platform::Kick, "ana", now));
        assert!(!cooldowns.admit(&chat, gif, Platform::Kick, "ana", now));
        assert!(cooldowns.admit(&chat, gif, Platform::Kick, "luis", now));
    }
}
