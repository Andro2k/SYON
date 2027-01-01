use regex::{Regex, RegexBuilder};
use std::{
    collections::{HashMap, VecDeque},
    time::{Duration, Instant},
};
use syon_app::{ChatCommand, ChatSettings, ChatUserFilter, MinimumChatRole};
use syon_domain::{ChatMessage, ChatRoles, Event, EventKind, MessageId, Platform};

const MAX_TRACKED: usize = 4096;

/// Salida aceptada por las reglas de chat, aún sin realizar I/O de red.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ChatResponse {
    pub platforms: Vec<Platform>,
    pub text: String,
}

/// Estado monotónico y acotado para duplicados y enfriamientos.
#[derive(Default)]
pub(crate) struct ChatAutomation {
    ids: VecDeque<(Platform, String, Instant)>,
    fingerprints: VecDeque<(Platform, String, Instant)>,
    cooldowns: VecDeque<(Platform, String, String, Instant)>,
    response_cooldowns: VecDeque<(Platform, String, Instant)>,
    last_send: [Option<Instant>; 3],
    /// Valor que tenía `last_send` antes de la última decisión de cada plataforma, para devolverlo
    /// si el envío falla (véase [`ChatAutomation::release_send_slot`]).
    prior_send: [Option<Instant>; 3],
    echoes: VecDeque<(Platform, String, Option<String>, Instant)>,
    unknown_identity_skips: u64,
    /// Expresiones regulares ya compiladas; `None` si no son válidas.
    patterns: HashMap<String, Option<Regex>>,
}

impl ChatAutomation {
    /// Decide una respuesta para `event`; los mensajes propios o inciertos nunca avanzan el estado.
    pub(crate) fn process(
        &mut self,
        settings: &ChatSettings,
        event: &Event,
        now: Instant,
    ) -> Option<ChatResponse> {
        let EventKind::Chat(message) = &event.kind else {
            return None;
        };
        let allowed = may_give_commands(message, &settings.prefix);
        if (message.is_self == Some(true) && !allowed)
            || self.consume_echo(event.platform, message, now)
        {
            return None;
        }
        if !allowed || message.author_id.is_none() {
            if message.is_self.is_none() || message.author_id.is_none() {
                self.unknown_identity_skips = self.unknown_identity_skips.saturating_add(1);
                if self.unknown_identity_skips == 1 {
                    log::warn!("{}", unknown_identity_warning(event.platform));
                } else if self.unknown_identity_skips.is_multiple_of(100) {
                    log::debug!(
                        "engine: {} mensajes sin identidad/autoria verificable se excluyeron de automatización",
                        self.unknown_identity_skips
                    );
                }
            }
            return None;
        }
        self.prune(now, settings);
        if self.duplicate(event.platform, message, now) || filtered(settings, message) {
            return None;
        }
        let (command, args) = self.matching(settings, event.platform, message)?;
        let user_key = message
            .author_id
            .as_deref()
            .unwrap_or_default()
            .to_lowercase();
        let command_key = command.name.to_lowercase();
        if self.cooldowns.iter().any(|(platform, user, name, until)| {
            *platform == event.platform && user == &user_key && name == &command_key && now < *until
        }) {
            return None;
        }
        let platform_name = match event.platform {
            Platform::Kick => "kick",
            Platform::Twitch => "twitch",
            Platform::YouTube => "youtube",
        };
        let text = expand(
            &command.response,
            &plain(&message.author.name),
            platform_name,
            &plain(args),
        );
        if text.is_empty() {
            return None;
        }
        // Lo que escribe el espectador no puede abrir la respuesta con otro comando: ni con el
        // prefijo propio (otro bot lo ejecutaría) ni con `/` o `.` (comandos de plataforma).
        let opens_command = |value: &str| {
            value.starts_with(['/', '.']) || value.starts_with(settings.prefix.as_str())
        };
        if opens_command(&text) && !opens_command(command.response.trim_start()) {
            log::debug!("engine: respuesta descartada: el texto del usuario abría con un comando");
            return None;
        }
        let response_key = text.to_lowercase();
        // La espera general de respuestas iguales nunca alarga la que se eligió para este comando.
        let response_wait = Duration::from_secs(
            settings
                .response_cooldown_seconds
                .min(command.cooldown_seconds),
        );
        // Se responde en la plataforma donde se pidió.
        let platforms: Vec<_> = std::iter::once(event.platform)
            .filter(|platform| {
                let index = platform_index(*platform);
                let interval_elapsed = self.last_send[index].is_none_or(|at| {
                    now.duration_since(at)
                        >= Duration::from_secs(settings.platform_interval_seconds)
                });
                let response_elapsed =
                    !self
                        .response_cooldowns
                        .iter()
                        .any(|(recent_platform, value, at)| {
                            *recent_platform == *platform
                                && value == &response_key
                                && now.duration_since(*at) < response_wait
                        });
                interval_elapsed && response_elapsed
            })
            .collect();
        if platforms.is_empty() {
            return None;
        }
        self.cooldowns.push_back((
            event.platform,
            user_key,
            command_key,
            now + Duration::from_secs(command.cooldown_seconds),
        ));
        for platform in &platforms {
            self.response_cooldowns
                .push_back((*platform, response_key.clone(), now));
            let index = platform_index(*platform);
            self.prior_send[index] = self.last_send[index];
            self.last_send[index] = Some(now);
        }
        while self.response_cooldowns.len() > MAX_TRACKED {
            self.response_cooldowns.pop_front();
        }
        Some(ChatResponse { platforms, text })
    }

    /// El comando que activa `message` en `platform` y sus argumentos. Un nombre o alias gana a una
    /// expresión regular, que recibe como argumentos el mensaje entero.
    fn matching<'a>(
        &mut self,
        settings: &'a ChatSettings,
        platform: Platform,
        message: &'a ChatMessage,
    ) -> Option<(&'a ChatCommand, &'a str)> {
        let usable = |command: &ChatCommand| {
            command.enabled
                && (command.platforms.is_empty() || command.platforms.contains(&platform))
                && allows(&command.allowed_roles, message.roles)
        };
        if let Some((name, args)) = parse_command(&settings.prefix, &message.text)
            && let Some(command) = settings.commands.iter().find(|command| {
                command.pattern.is_none()
                    && names(command).any(|candidate| candidate.eq_ignore_ascii_case(name))
            })
        {
            return usable(command).then_some((command, args));
        }
        let command = settings.commands.iter().find(|command| {
            usable(command)
                && command.pattern.as_ref().is_some_and(|pattern| {
                    self.patterns
                        .entry(pattern.clone())
                        .or_insert_with(|| {
                            compile(pattern)
                                .inspect_err(|error| log::warn!("engine: regex ignorada: {error}"))
                                .ok()
                        })
                        .as_ref()
                        .is_some_and(|regex| regex.is_match(&message.text))
                })
        })?;
        Some((command, message.text.as_str()))
    }

    /// Devuelve el hueco entre envíos de `platform` cuando el envío decidido en `decided_at` falló.
    ///
    /// El hueco se ocupa al decidir, antes de enviar, para que dos decisiones seguidas no pasen a la
    /// vez el límite de `platform_interval_seconds`. Si el envío no llegó a salir, no hay nada que
    /// espaciar y el siguiente puede ir enseguida. Solo se revierte si esa decisión sigue siendo la
    /// última de la plataforma; si otra posterior ya ocupó el hueco, se deja como está.
    pub(crate) fn release_send_slot(&mut self, platform: Platform, decided_at: Instant) {
        let index = platform_index(platform);
        if self.last_send[index] == Some(decided_at) {
            self.last_send[index] = self.prior_send[index];
        }
    }

    /// Reserva el hueco de envío de `platform` para un mensaje que no es respuesta a un comando (un
    /// temporizador): devuelve `false` si el último mensaje de SYON a esa plataforma salió hace menos de
    /// `interval_seconds`. Con `true`, el hueco queda ocupado y, si el envío falla, se devuelve con
    /// [`ChatAutomation::release_send_slot`].
    pub(crate) fn take_send_slot(
        &mut self,
        platform: Platform,
        interval_seconds: u64,
        now: Instant,
    ) -> bool {
        let index = platform_index(platform);
        let waiting = self.last_send[index].is_some_and(|at| {
            now.saturating_duration_since(at) < Duration::from_secs(interval_seconds)
        });
        if waiting {
            return false;
        }
        self.prior_send[index] = self.last_send[index];
        self.last_send[index] = Some(now);
        true
    }

    /// Si `message` es el eco de algo que SYON envió, sin consumirlo. Sirve para no contar como línea de
    /// una persona lo que mandó un temporizador.
    pub(crate) fn is_own_echo(
        &self,
        platform: Platform,
        message: &ChatMessage,
        now: Instant,
    ) -> bool {
        self.echo_index(platform, message, now).is_some()
    }

    /// Registra el texto exacto antes de iniciar el envío para absorber ecos tempranos.
    pub(crate) fn register_send(&mut self, platform: Platform, text: &str, now: Instant) {
        self.echoes.push_back((
            platform,
            text.to_owned(),
            None,
            now + Duration::from_secs(30),
        ));
        while self.echoes.len() > MAX_TRACKED {
            self.echoes.pop_front();
        }
    }

    /// Asocia el id devuelto por la plataforma o elimina la correlación si el envío falló.
    pub(crate) fn complete_send(
        &mut self,
        platform: Platform,
        text: &str,
        id: Option<&MessageId>,
        succeeded: bool,
    ) {
        let Some(index) = self
            .echoes
            .iter()
            .rposition(|(p, value, id, _)| *p == platform && value == text && id.is_none())
        else {
            return;
        };
        if succeeded {
            self.echoes[index].2 = id.map(|value| value.as_str().to_owned());
        } else {
            self.echoes.remove(index);
        }
    }

    /// Posición del eco de `message` entre los que aún no caducaron. Con el id ya conocido solo vale el
    /// id; el texto solo sirve mientras el id está pendiente y no se sabe que el mensaje es ajeno, para
    /// no tragarse la copia de otra persona.
    fn echo_index(&self, platform: Platform, message: &ChatMessage, now: Instant) -> Option<usize> {
        self.echoes.iter().position(|(p, text, id, expires)| {
            *p == platform
                && *expires > now
                && match id {
                    Some(known) => known == message.id.as_str(),
                    None => message.is_self != Some(false) && text == &message.text,
                }
        })
    }

    fn consume_echo(&mut self, platform: Platform, message: &ChatMessage, now: Instant) -> bool {
        self.echoes.retain(|(_, _, _, expires)| *expires > now);
        if let Some(index) = self.echo_index(platform, message, now) {
            self.echoes.remove(index);
            true
        } else {
            false
        }
    }

    fn duplicate(&mut self, platform: Platform, message: &ChatMessage, now: Instant) -> bool {
        let fingerprint = format!(
            "{}:{}",
            message
                .author_id
                .as_deref()
                .unwrap_or_default()
                .to_lowercase(),
            message.text.to_lowercase()
        );
        let duplicate_id = self
            .ids
            .iter()
            .any(|(seen_platform, id, _)| *seen_platform == platform && id == message.id.as_str());
        let duplicate_content = self
            .fingerprints
            .iter()
            .any(|(seen_platform, value, _)| *seen_platform == platform && value == &fingerprint);
        self.ids
            .push_back((platform, message.id.as_str().to_owned(), now));
        self.fingerprints.push_back((platform, fingerprint, now));
        while self.ids.len() > MAX_TRACKED {
            self.ids.pop_front();
        }
        while self.fingerprints.len() > MAX_TRACKED {
            self.fingerprints.pop_front();
        }
        duplicate_id || duplicate_content
    }

    fn prune(&mut self, now: Instant, settings: &ChatSettings) {
        let duplicate_ttl = Duration::from_secs(settings.duplicate_window_seconds);
        while self
            .ids
            .front()
            .is_some_and(|(_, _, at)| now.duration_since(*at) >= duplicate_ttl)
        {
            self.ids.pop_front();
        }
        while self
            .fingerprints
            .front()
            .is_some_and(|(_, _, at)| now.duration_since(*at) >= duplicate_ttl)
        {
            self.fingerprints.pop_front();
        }
        // Cada comando tiene su espera, así que no vencen en el orden en que entraron.
        self.cooldowns.retain(|(_, _, _, until)| now < *until);
        while self.cooldowns.len() > MAX_TRACKED {
            self.cooldowns.pop_front();
        }
        while self.response_cooldowns.front().is_some_and(|(_, _, at)| {
            now.duration_since(*at) >= Duration::from_secs(settings.response_cooldown_seconds)
        }) {
            self.response_cooldowns.pop_front();
        }
    }
}

/// Sustituye `{user}`, `{platform}` y `{args}` en una sola pasada: el valor de una variable nunca se
/// vuelve a interpretar como otra variable.
fn expand(template: &str, user: &str, platform: &str, args: &str) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let tail = &rest[open..];
        let (value, len) = if tail.starts_with("{user}") {
            (user, 6)
        } else if tail.starts_with("{platform}") {
            (platform, 10)
        } else if tail.starts_with("{args}") {
            (args, 6)
        } else {
            ("{", 1)
        };
        out.push_str(value);
        rest = &tail[len..];
    }
    out.push_str(rest);
    out.trim().to_owned()
}

/// Texto de un espectador como texto plano de una sola línea: los caracteres de control (saltos de
/// línea incluidos) pasan a espacios y los espacios repetidos se juntan.
pub(crate) fn plain(value: &str) -> String {
    value
        .split(|c: char| c.is_control() || c.is_whitespace())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn names(command: &ChatCommand) -> impl Iterator<Item = &str> {
    std::iter::once(command.name.as_str()).chain(command.aliases.iter().map(String::as_str))
}

/// Si el mensaje puede dar órdenes: el de otra persona, o el de la cuenta autenticada (el streamer) cuando empieza
/// por el prefijo. Lo que SYON contesta por sí mismo no empieza por él, así que no se responde a sí mismo.
pub(crate) fn may_give_commands(message: &ChatMessage, prefix: &str) -> bool {
    match message.is_self {
        Some(false) => true,
        Some(true) => !prefix.is_empty() && message.text.starts_with(prefix),
        None => false,
    }
}

pub(crate) fn parse_command<'a>(prefix: &str, text: &'a str) -> Option<(&'a str, &'a str)> {
    let body = text.strip_prefix(prefix)?;
    let body = body.trim_start_matches(char::is_whitespace);
    let split = body.find(char::is_whitespace).unwrap_or(body.len());
    let name = &body[..split];
    if name.is_empty() {
        return None;
    }
    Some((name, body[split..].trim()))
}

fn compile(pattern: &str) -> Result<Regex, String> {
    let regex = RegexBuilder::new(pattern)
        .size_limit(1 << 20)
        .build()
        .map_err(|error| error.to_string())?;
    if regex.is_match("") {
        return Err("coincide con un texto vacío: respondería a cualquier mensaje".to_owned());
    }
    Ok(regex)
}

/// Comprueba que `pattern` sirve para activar un comando.
///
/// # Errors
///
/// Explica el fallo de sintaxis, o que la expresión coincidiría con cualquier mensaje.
pub fn check_pattern(pattern: &str) -> Result<(), String> {
    compile(pattern).map(drop)
}

/// Si `roles` permite usar un comando limitado a `allowed`.
pub(crate) fn allows(allowed: &[MinimumChatRole], roles: ChatRoles) -> bool {
    allowed.is_empty()
        || roles.broadcaster
        || allowed.iter().any(|role| match role {
            MinimumChatRole::Everyone => true,
            MinimumChatRole::Subscriber => roles.subscriber,
            MinimumChatRole::Vip => roles.vip,
            MinimumChatRole::Moderator => roles.moderator,
            MinimumChatRole::Broadcaster => false,
        })
}

/// Si `roles` alcanza el nivel `minimum`. La jerarquía es acumulativa: cada nivel incluye a los de arriba.
pub(crate) fn authorized(minimum: MinimumChatRole, roles: ChatRoles) -> bool {
    match minimum {
        MinimumChatRole::Everyone => true,
        MinimumChatRole::Subscriber => {
            roles.subscriber || roles.vip || roles.moderator || roles.broadcaster
        }
        MinimumChatRole::Vip => roles.vip || roles.moderator || roles.broadcaster,
        MinimumChatRole::Moderator => roles.moderator || roles.broadcaster,
        MinimumChatRole::Broadcaster => roles.broadcaster,
    }
}

/// Si el autor de `message` está en `users`, por id (sin distinguir mayúsculas) o por nombre visible.
pub(crate) fn is_ignored(users: &[ChatUserFilter], message: &ChatMessage) -> bool {
    users.iter().any(|user| {
        user.author_id.as_deref().is_some_and(|id| {
            message
                .author_id
                .as_deref()
                .is_some_and(|actual| actual.eq_ignore_ascii_case(id))
        }) || user
            .name
            .as_deref()
            .is_some_and(|name| message.author.name.eq_ignore_ascii_case(name))
    })
}

/// Si `lowered` (ya en minúsculas) contiene alguna de `phrases`, sin distinguir mayúsculas.
pub(crate) fn contains_any(phrases: &[String], lowered: &str) -> bool {
    phrases
        .iter()
        .any(|phrase| lowered.contains(&phrase.to_lowercase()))
}

pub(crate) fn filtered(settings: &ChatSettings, message: &ChatMessage) -> bool {
    if is_ignored(&settings.ignored_users, message) {
        return true;
    }
    let text = message.text.to_lowercase();
    if contains_any(&settings.blocked_phrases, &text) {
        return true;
    }
    !settings.required_phrases.is_empty() && !contains_any(&settings.required_phrases, &text)
}

fn platform_index(platform: Platform) -> usize {
    match platform {
        Platform::Kick => 0,
        Platform::Twitch => 1,
        Platform::YouTube => 2,
    }
}

/// Explica por qué un chat con identidad desconocida se excluye de la automatización.
fn unknown_identity_warning(platform: Platform) -> String {
    let (name, reason) = match platform {
        Platform::YouTube => ("YouTube", "revisa la forma de la respuesta del chat"),
        Platform::Kick => (
            "Kick",
            "sin las credenciales de la aplicación no se verifica la identidad propia; si las credenciales sí están presentes, revisa los campos del feed",
        ),
        Platform::Twitch => (
            "Twitch",
            "si pasa con todos los chats de esa plataforma, revisa los campos del feed",
        ),
    };
    format!(
        "engine: un chat de {name} se excluyó de la automatización por no traer identidad o autoría verificable; {reason}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use syon_domain::{MessageId, Timestamp, User};

    fn event(text: &str, id: &str, roles: ChatRoles) -> Event {
        Event {
            platform: Platform::Twitch,
            received_at: Timestamp::from_unix_ms(1),
            kind: EventKind::Chat(ChatMessage {
                id: MessageId::new(id),
                author: User::new("ana"),
                author_id: Some("42".into()),
                roles,
                is_self: Some(false),
                text: text.into(),
                emotes: Vec::new(),
                color: None,
            }),
        }
    }

    fn command(role: MinimumChatRole) -> ChatCommand {
        ChatCommand {
            name: "saluda".into(),
            aliases: vec!["hi".into()],
            response: "Hola {user} {platform} {args}".into(),
            enabled: true,
            platforms: vec![],
            allowed_roles: match role {
                MinimumChatRole::Everyone => vec![],
                role => vec![role],
            },
            pattern: None,
            cooldown_seconds: 5,
        }
    }

    #[test]
    fn parser_acepta_argumentos_con_espacios_unicode_y_alias_sin_importar_mayusculas() {
        assert_eq!(
            parse_command("!", "!HOLA\tmañana　🙂"),
            Some(("HOLA", "mañana　🙂"))
        );
        assert_eq!(parse_command("!", "hola"), None);
    }

    #[test]
    fn jerarquia_acumulativa_de_roles_es_exacta() {
        let roles = [
            ChatRoles::default(),
            ChatRoles {
                subscriber: true,
                ..Default::default()
            },
            ChatRoles {
                vip: true,
                ..Default::default()
            },
            ChatRoles {
                moderator: true,
                ..Default::default()
            },
            ChatRoles {
                broadcaster: true,
                ..Default::default()
            },
        ];
        let levels = [
            MinimumChatRole::Everyone,
            MinimumChatRole::Subscriber,
            MinimumChatRole::Vip,
            MinimumChatRole::Moderator,
            MinimumChatRole::Broadcaster,
        ];
        let expected = [
            [true, false, false, false, false],
            [true, true, false, false, false],
            [true, true, true, false, false],
            [true, true, true, true, false],
            [true, true, true, true, true],
        ];
        for (r, roles) in roles.into_iter().enumerate() {
            for (l, level) in levels.into_iter().enumerate() {
                assert_eq!(authorized(level, roles), expected[r][l]);
            }
        }
    }

    #[test]
    fn el_streamer_usa_comandos_y_la_autoria_desconocida_no_se_despacha() {
        let mut settings = ChatSettings::default();
        settings.commands.push(command(MinimumChatRole::Everyone));
        let mut own = event("!saluda", "1", ChatRoles::default());
        let mut own_text = event("saluda", "3", ChatRoles::default());
        if let EventKind::Chat(message) = &mut own_text.kind {
            message.is_self = Some(true);
        }
        if let EventKind::Chat(message) = &mut own.kind {
            message.is_self = Some(true);
        }
        let mut unknown = event("!saluda", "2", ChatRoles::default());
        if let EventKind::Chat(message) = &mut unknown.kind {
            message.is_self = None;
        }
        let mut automation = ChatAutomation::default();
        let now = Instant::now();
        assert!(automation.process(&settings, &own_text, now).is_none());
        assert!(automation.process(&settings, &own, now).is_some());
        assert!(automation.process(&settings, &unknown, now).is_none());
        assert_eq!(automation.unknown_identity_skips, 1);
    }

    #[test]
    fn aviso_de_identidad_de_kick_distingue_credenciales_de_feed() {
        let warning = unknown_identity_warning(Platform::Kick);
        assert!(
            warning.contains("sin las credenciales de la aplicación"),
            "{warning}"
        );
        assert!(
            warning.contains("si las credenciales sí están presentes"),
            "{warning}"
        );
        assert!(warning.contains("campos del feed"), "{warning}");
    }

    #[test]
    fn sustituciones_alias_filtros_deduplicacion_y_destino_de_origen() {
        let now = Instant::now();
        let mut settings = ChatSettings::default();
        settings.commands.push(command(MinimumChatRole::Everyone));
        let mut automation = ChatAutomation::default();
        let input = event("!HI mañana", "1", ChatRoles::default());
        assert_eq!(
            automation.process(&settings, &input, now),
            Some(ChatResponse {
                platforms: vec![Platform::Twitch],
                text: "Hola ana twitch mañana".into()
            })
        );
        assert!(
            automation
                .process(&settings, &input, now + Duration::from_secs(2))
                .is_none()
        );
        settings.blocked_phrases.push("!hi".into());
        assert!(
            ChatAutomation::default()
                .process(&settings, &input, now)
                .is_none()
        );
    }

    #[test]
    fn eco_propio_esperado_se_consume_una_vez_y_no_dispara_otra_respuesta() {
        let now = Instant::now();
        let mut settings = ChatSettings::default();
        settings.commands.push(command(MinimumChatRole::Everyone));
        let mut automation = ChatAutomation::default();
        automation.register_send(Platform::Twitch, "respuesta", now);
        let mut echo = event("respuesta", "echo-id", ChatRoles::default());
        if let EventKind::Chat(message) = &mut echo.kind {
            message.is_self = None;
            message.author_id = None;
        }
        assert!(automation.process(&settings, &echo, now).is_none());
        assert!(automation.process(&settings, &echo, now).is_none());
    }

    #[test]
    fn error_de_envio_elimina_la_correlacion_pendiente() {
        let now = Instant::now();
        let mut settings = ChatSettings::default();
        settings.commands.push(command(MinimumChatRole::Everyone));
        let mut automation = ChatAutomation::default();
        automation.register_send(Platform::Twitch, "respuesta", now);
        automation.complete_send(Platform::Twitch, "respuesta", None, false);
        let mut message = event("respuesta", "foreign", ChatRoles::default());
        if let EventKind::Chat(chat) = &mut message.kind {
            chat.is_self = Some(false);
        }
        assert!(automation.process(&settings, &message, now).is_none());
        let mut command_event = event("!saluda", "command", ChatRoles::default());
        if let EventKind::Chat(chat) = &mut command_event.kind {
            chat.is_self = Some(false);
        }
        assert!(automation.process(&settings, &command_event, now).is_some());
    }

    #[test]
    fn un_envio_fallido_libera_el_hueco_entre_envios_y_uno_correcto_lo_conserva() {
        let now = Instant::now();
        let mut settings = ChatSettings {
            platform_interval_seconds: 5,
            response_cooldown_seconds: 0,
            ..ChatSettings::default()
        };
        settings.commands.push(command(MinimumChatRole::Everyone));
        let mut automation = ChatAutomation::default();
        let other_user = |text: &str, id: &str, author: &str| {
            let mut message = event(text, id, ChatRoles::default());
            if let EventKind::Chat(chat) = &mut message.kind {
                chat.author = User::new(author);
                chat.author_id = Some(author.into());
            }
            message
        };

        let first = other_user("!saluda", "first", "ana");
        assert!(automation.process(&settings, &first, now).is_some());
        let at = now + Duration::from_secs(1);
        let second = other_user("!saluda", "second", "luis");
        assert!(automation.process(&settings, &second, at).is_none());

        automation.release_send_slot(Platform::Twitch, now);
        let third = other_user("!saluda", "third", "eva");
        assert!(automation.process(&settings, &third, at).is_some());

        // Con el envío anterior correcto el hueco sigue ocupado.
        let fourth = other_user("!saluda", "fourth", "sol");
        assert!(
            automation
                .process(&settings, &fourth, at + Duration::from_secs(1))
                .is_none()
        );
    }

    #[test]
    fn liberar_el_hueco_de_una_decision_antigua_no_toca_a_una_posterior() {
        let now = Instant::now();
        let mut settings = ChatSettings {
            platform_interval_seconds: 1,
            response_cooldown_seconds: 0,
            ..ChatSettings::default()
        };
        settings.commands.push(command(MinimumChatRole::Everyone));
        let mut automation = ChatAutomation::default();
        let first = event("!saluda", "first", ChatRoles::default());
        assert!(automation.process(&settings, &first, now).is_some());
        let later = now + Duration::from_secs(2);
        let mut second = event("!saluda", "second", ChatRoles::default());
        if let EventKind::Chat(chat) = &mut second.kind {
            chat.author = User::new("luis");
            chat.author_id = Some("43".into());
        }
        assert!(automation.process(&settings, &second, later).is_some());

        // El fallo de la primera llega tarde: no debe liberar el hueco de la segunda.
        automation.release_send_slot(Platform::Twitch, now);
        let mut third = event("!saluda", "third", ChatRoles::default());
        if let EventKind::Chat(chat) = &mut third.kind {
            chat.author = User::new("eva");
            chat.author_id = Some("44".into());
        }
        assert!(automation.process(&settings, &third, later).is_none());
    }

    #[test]
    fn cooldown_por_usuario_y_comando_y_lista_de_origen_se_aplican() {
        let now = Instant::now();
        let mut settings = ChatSettings {
            duplicate_window_seconds: 1,
            ..ChatSettings::default()
        };
        let mut configured = command(MinimumChatRole::Everyone);
        configured.platforms = vec![Platform::Kick];
        settings.commands.push(configured);
        let mut automation = ChatAutomation::default();
        let mut first = event("!saluda uno", "1", ChatRoles::default());
        if let EventKind::Chat(message) = &mut first.kind {
            message.is_self = Some(false);
        }
        assert!(automation.process(&settings, &first, now).is_none());
        if let EventKind::Chat(message) = &mut first.kind {
            message.text = "!saluda dos".into();
            message.id = MessageId::new("2");
        }
        if let EventKind::Chat(message) = &mut first.kind {
            message.author_id = Some("42".into());
        }
        // El origen Twitch no está en la lista permitida.
        assert!(
            automation
                .process(&settings, &first, now + Duration::from_secs(6))
                .is_none()
        );
        settings.commands[0].platforms.clear();
        if let EventKind::Chat(message) = &mut first.kind {
            message.text = "!saluda dos alternativo".into();
            message.id = MessageId::new("allowed");
        }
        assert!(
            automation
                .process(&settings, &first, now + Duration::from_secs(6))
                .is_some()
        );
        let mut second = event("!saluda tres", "3", ChatRoles::default());
        if let EventKind::Chat(message) = &mut second.kind {
            message.is_self = Some(false);
        }
        assert!(
            automation
                .process(&settings, &second, now + Duration::from_secs(7))
                .is_none()
        );
        assert!(
            automation
                .process(&settings, &second, now + Duration::from_secs(12))
                .is_some()
        );
    }

    #[test]
    fn respuesta_identica_tiene_enfriamiento_por_plataforma() {
        let now = Instant::now();
        let mut settings = ChatSettings {
            duplicate_window_seconds: 1,
            ..ChatSettings::default()
        };
        settings.commands.push(command(MinimumChatRole::Everyone));
        settings.commands[0].response = "respuesta fija".into();
        let mut automation = ChatAutomation::default();
        let mut first = event("!saluda", "a", ChatRoles::default());
        if let EventKind::Chat(message) = &mut first.kind {
            message.is_self = Some(false);
        }
        assert!(automation.process(&settings, &first, now).is_some());
        let mut second = event("!saluda", "b", ChatRoles::default());
        if let EventKind::Chat(message) = &mut second.kind {
            message.is_self = Some(false);
            message.author_id = Some("43".into());
        }
        assert!(
            automation
                .process(&settings, &second, now + Duration::from_secs(2))
                .is_none()
        );
        assert!(
            automation
                .process(&settings, &second, now + Duration::from_secs(6))
                .is_some()
        );
    }

    #[test]
    fn se_responde_donde_se_pide_y_alli_se_aplica_el_enfriamiento() {
        let now = Instant::now();
        let mut settings = ChatSettings {
            duplicate_window_seconds: 1,
            platform_interval_seconds: 1,
            response_cooldown_seconds: 5,
            ..ChatSettings::default()
        };
        let mut configured = command(MinimumChatRole::Everyone);
        configured.response = "respuesta fija".into();
        settings.commands.push(configured);
        let mut automation = ChatAutomation::default();

        let mut first = event("!saluda", "first", ChatRoles::default());
        first.platform = Platform::Kick;
        assert_eq!(
            automation
                .process(&settings, &first, now)
                .unwrap()
                .platforms,
            vec![Platform::Kick]
        );

        let mut second = event("!saluda", "second", ChatRoles::default());
        second.platform = Platform::Kick;
        if let EventKind::Chat(message) = &mut second.kind {
            message.author_id = Some("43".into());
        }
        assert!(
            automation
                .process(&settings, &second, now + Duration::from_secs(2))
                .is_none()
        );
    }

    #[test]
    fn un_mensaje_ajeno_con_el_mismo_texto_no_consume_el_eco_pendiente() {
        let now = Instant::now();
        let settings = ChatSettings::default();
        let mut automation = ChatAutomation::default();
        automation.register_send(Platform::Twitch, "respuesta", now);
        let copy = event("respuesta", "otra-persona", ChatRoles::default());
        assert!(automation.process(&settings, &copy, now).is_none());
        assert_eq!(automation.echoes.len(), 1);
    }

    #[test]
    fn con_el_id_conocido_el_eco_se_reconoce_solo_por_id() {
        let now = Instant::now();
        let settings = ChatSettings::default();
        let mut automation = ChatAutomation::default();
        automation.register_send(Platform::Twitch, "respuesta", now);
        automation.complete_send(
            Platform::Twitch,
            "respuesta",
            Some(&MessageId::new("mio-1")),
            true,
        );
        let copy = event("respuesta", "otra-persona", ChatRoles::default());
        assert!(automation.process(&settings, &copy, now).is_none());
        assert_eq!(automation.echoes.len(), 1);
        let mut echo = event("distinto", "mio-1", ChatRoles::default());
        if let EventKind::Chat(message) = &mut echo.kind {
            message.is_self = None;
        }
        assert!(automation.process(&settings, &echo, now).is_none());
        assert!(automation.echoes.is_empty());
    }

    #[test]
    fn una_variable_no_se_reinterpreta_y_el_texto_del_usuario_queda_en_una_linea() {
        assert_eq!(
            expand("Hola {user}: {args}", "{args}", "twitch", "uno\ndos"),
            "Hola {args}: uno\ndos"
        );
        assert_eq!(plain("uno\r\n  dos\u{7}tres"), "uno dos tres");
        assert_eq!(expand("{x} {", "a", "b", "c"), "{x} {");
    }

    #[test]
    fn el_texto_del_usuario_no_puede_abrir_la_respuesta_con_un_comando() {
        let mut settings = ChatSettings::default();
        let mut open = command(MinimumChatRole::Everyone);
        open.response = "{args}".into();
        settings.commands.push(open);
        let now = Instant::now();
        for (id, text) in [
            ("1", "!saluda /ban alguien"),
            ("2", "!saluda .timeout alguien"),
            ("3", "!saluda !otro"),
        ] {
            let mut automation = ChatAutomation::default();
            let input = event(text, id, ChatRoles::default());
            assert!(
                automation.process(&settings, &input, now).is_none(),
                "{text}"
            );
        }
        let mut automation = ChatAutomation::default();
        let normal = event("!saluda hola /ban", "4", ChatRoles::default());
        let response = automation.process(&settings, &normal, now).unwrap();
        assert_eq!(response.text, "hola /ban");
        let mut literal = command(MinimumChatRole::Everyone);
        literal.response = "/me saluda a {user}".into();
        let mut settings = ChatSettings::default();
        settings.commands.push(literal);
        let mut automation = ChatAutomation::default();
        let input = event("!saluda", "5", ChatRoles::default());
        assert!(automation.process(&settings, &input, now).is_some());
    }

    #[test]
    fn una_regex_activa_el_comando_en_cualquier_parte_del_mensaje() {
        let mut configured = command(MinimumChatRole::Everyone);
        configured.pattern = Some(r"(?i)\bdiscord\b".into());
        let settings = ChatSettings {
            commands: vec![configured],
            ..ChatSettings::default()
        };
        let message = event("pasa el Discord porfa", "regex", ChatRoles::default());
        let mut automation = ChatAutomation::default();
        assert!(
            automation
                .process(&settings, &message, Instant::now())
                .is_some()
        );
        assert!(check_pattern("(").is_err());
        assert!(check_pattern("a*").is_err());
    }

    #[test]
    fn el_hueco_de_envio_de_un_temporizador_respeta_el_intervalo_entre_mensajes_propios() {
        let mut automation = ChatAutomation::default();
        let now = Instant::now();
        assert!(automation.take_send_slot(Platform::Kick, 5, now));
        assert!(!automation.take_send_slot(Platform::Kick, 5, now + Duration::from_secs(4)));
        // Otra plataforma tiene su propio hueco.
        assert!(automation.take_send_slot(Platform::Twitch, 5, now + Duration::from_secs(4)));
        assert!(automation.take_send_slot(Platform::Kick, 5, now + Duration::from_secs(5)));
    }

    #[test]
    fn un_envio_fallido_devuelve_el_hueco_del_temporizador() {
        let mut automation = ChatAutomation::default();
        let now = Instant::now();
        assert!(automation.take_send_slot(Platform::Kick, 5, now));
        automation.release_send_slot(Platform::Kick, now);
        assert!(automation.take_send_slot(Platform::Kick, 5, now + Duration::from_secs(1)));
    }

    #[test]
    fn reconoce_el_eco_propio_sin_consumirlo() {
        let mut automation = ChatAutomation::default();
        let now = Instant::now();
        automation.register_send(Platform::Twitch, "sígueme", now);
        // Un mensaje que no se sabe si es propio: solo así vale el texto (ver `echo_index`).
        let mut echo = event("sígueme", "e1", ChatRoles::default());
        let EventKind::Chat(message) = &mut echo.kind else {
            unreachable!()
        };
        message.is_self = None;
        let message = message.clone();
        let message = &message;
        assert!(automation.is_own_echo(Platform::Twitch, message, now));
        assert!(automation.is_own_echo(Platform::Twitch, message, now));
        assert!(!automation.is_own_echo(Platform::Kick, message, now));
        assert!(!automation.is_own_echo(Platform::Twitch, message, now + Duration::from_secs(31)));
        assert!(
            automation
                .process(&ChatSettings::default(), &echo, now)
                .is_none()
        );
        assert!(!automation.is_own_echo(Platform::Twitch, message, now));
    }
}
