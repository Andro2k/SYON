//! Los widgets del overlay: un consumidor del bus que atiende sus comandos de chat, cuenta los chatters
//! del día, detecta combos y explosiones de emotes y traduce la encuesta y el mensaje fijado (diseño 009,
//! sección 7).
//!
//! La lógica vive en [`WidgetState`], sin runtime ni I/O: recibe un evento y un instante y devuelve lo que
//! hay que publicar, responder y guardar. [`WidgetService`] solo la conecta con el bus, el overlay, el chat
//! y el almacén. Los comandos no tocan el enfriamiento de F3 (`ChatAutomation`).

use crate::{
    ChatHandle, EventBus,
    builtin::{BuiltinCooldowns, invokes, permits},
    commands::{ChatResponse, contains_any, is_ignored, parse_command, plain},
    overlay_chat::is_command,
};
use std::{
    sync::Arc,
    time::{Duration, SystemTime},
};
use syon_app::{
    BuiltinCommand, ChatSettings, ChatterCount, ChatterDay, ClockPhase, Countdown, DeathCounter,
    EmoteBurst, EmoteCombo, EmoteRef, OverlayEvent, OverlayExplosionSettings, OverlayPublisher,
    OverlayWidgetsSettings, PollState, Score, Settings, Shoutout, Stopwatch, TopChatters, Widget,
    WidgetEvent, WidgetPersistentState, WidgetStateStore,
};
use syon_domain::{ChatMessage, Event, EventKind, Platform, Timestamp};
use tokio::{runtime::Handle, sync::watch, task::JoinHandle, time::MissedTickBehavior};

/// Capacidad de la cola de eventos de este consumidor.
const QUEUE_CAPACITY: usize = 256;
/// Cada cuánto se publican y guardan los chatters y se comprueba el cambio de día.
const FLUSH_INTERVAL: Duration = Duration::from_secs(1);
const DAY_MS: i64 = 86_400_000;
/// Un temporizador no pasa de un día.
const MAX_TIMER_MS: u64 = 86_400_000;
/// Tope de los contadores puestos a mano.
const MAX_COUNTER: u64 = 1_000_000_000;
/// Separación mínima entre dos explosiones de emotes.
const BURST_INTERVAL_MS: i64 = 200;
/// Emotes que viajan en una explosión.
const MAX_BURST_EMOTES: usize = 20;
/// Personas distintas que se cuentan por día; evita crecer sin límite si alguien inunda el chat.
const MAX_CHATTERS_PER_DAY: usize = 5_000;
/// Largo máximo del nombre de un canal en un shoutout.
const MAX_CHANNEL_LEN: usize = 25;

/// Lo que hay que hacer tras un evento.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Reaction {
    /// Estados que publicar en las pantallas.
    pub events: Vec<WidgetEvent>,
    /// Respuestas que mandar al chat.
    pub replies: Vec<ChatResponse>,
    /// Si hay que guardar ya el estado duradero.
    pub save: bool,
}

/// Seguimiento de la repetición de un emote en una plataforma.
#[derive(Debug, Clone)]
struct ComboRun {
    emote_id: String,
    count: u32,
    last_ms: i64,
}

/// Estado y reglas de los widgets. No hace I/O: lo que decide lo devuelve en una [`Reaction`].
pub(crate) struct WidgetState {
    chat: ChatSettings,
    widgets: OverlayWidgetsSettings,
    explosion: OverlayExplosionSettings,
    persistent: WidgetPersistentState,
    countdown: Countdown,
    stopwatch: Stopwatch,
    combos: [Option<ComboRun>; 3],
    last_emote: Option<EmoteRef>,
    last_burst_ms: Option<i64>,
    chatters_dirty: bool,
    published_day: i64,
    builtin_cooldowns: BuiltinCooldowns,
}

/// Ajustes de widgets que se pueden cambiar con SYON abierto: los activos, sus comandos y la explosión.
pub(crate) type WidgetLive = (OverlayWidgetsSettings, OverlayExplosionSettings);

/// Los canales por los que el servicio de widgets se entera de ajustes nuevos con SYON abierto.
pub(crate) struct WidgetChannels {
    /// Reglas del chat, de las que solo se leen los comandos integrados.
    pub(crate) rules: watch::Receiver<ChatSettings>,
    /// Widgets activos, sus comandos y la explosión.
    pub(crate) live: watch::Receiver<WidgetLive>,
}

impl WidgetState {
    /// Aplica ajustes nuevos sin tocar los contadores, el cronómetro ni el temporizador. Devuelve la
    /// visibilidad de cada widget, para que las pantallas abiertas se enteren de cuáles están activos.
    pub(crate) fn reconfigure(&mut self, live: WidgetLive) -> Vec<WidgetEvent> {
        (self.widgets, self.explosion) = live;
        Widget::ALL
            .iter()
            .map(|&widget| WidgetEvent::Visibility {
                widget,
                visible: self.widgets.is_enabled(widget),
            })
            .collect()
    }

    /// Crea el estado con lo que había guardado.
    pub(crate) fn new(settings: &Settings, persistent: WidgetPersistentState, now_ms: i64) -> Self {
        Self {
            chat: settings.chat.clone(),
            widgets: settings.overlay.widgets.clone(),
            explosion: settings.overlay.emote_explosion.clone(),
            persistent,
            countdown: Countdown::new(),
            stopwatch: Stopwatch::new(),
            combos: [None, None, None],
            last_emote: None,
            builtin_cooldowns: BuiltinCooldowns::default(),
            last_burst_ms: None,
            chatters_dirty: false,
            published_day: utc_day(now_ms),
        }
    }

    /// Lo que hay guardado, para escribirlo en el almacén.
    pub(crate) fn persistent(&self) -> &WidgetPersistentState {
        &self.persistent
    }

    /// Estados con los que arrancan las pantallas: visibilidad de cada widget y los contadores. Así una
    /// página que se conecte antes del primer comando ya recibe su estado.
    pub(crate) fn initial_events(&mut self, now_ms: i64) -> Vec<WidgetEvent> {
        let mut events: Vec<WidgetEvent> = Widget::ALL
            .iter()
            .map(|&widget| WidgetEvent::Visibility {
                widget,
                visible: self.widgets.is_enabled(widget),
            })
            .collect();
        events.push(WidgetEvent::DeathCounter(DeathCounter {
            count: self.persistent.deaths,
        }));
        events.push(WidgetEvent::Score(self.persistent.score));
        events.push(WidgetEvent::Chatters(self.top(now_ms)));
        events.push(WidgetEvent::Timer(self.countdown.snapshot(now_ms)));
        events.push(WidgetEvent::Stopwatch(self.stopwatch.snapshot()));
        events
    }

    /// Atiende un evento del bus.
    pub(crate) fn handle(&mut self, event: &Event, now_ms: i64) -> Reaction {
        let mut reaction = Reaction::default();
        match &event.kind {
            EventKind::Chat(message) => {
                self.on_chat(event.platform, message, now_ms, &mut reaction)
            }
            EventKind::PollUpdated(snapshot) if self.widgets.is_enabled(Widget::Poll) => {
                reaction
                    .events
                    .push(WidgetEvent::Poll(Some(PollState::from_snapshot(
                        snapshot, now_ms,
                    ))));
            }
            EventKind::PollDeleted if self.widgets.is_enabled(Widget::Poll) => {
                reaction.events.push(WidgetEvent::Poll(None));
            }
            EventKind::PinnedMessageUpdated(pinned) if self.widgets.is_enabled(Widget::Pinned) => {
                reaction
                    .events
                    .push(WidgetEvent::Pinned(Some(pinned.clone())));
            }
            EventKind::PinnedMessageCleared if self.widgets.is_enabled(Widget::Pinned) => {
                reaction.events.push(WidgetEvent::Pinned(None));
            }
            _ => {}
        }
        reaction
    }

    /// Tarea periódica: si hubo mensajes contados o cambió el día UTC, devuelve el top vigente y `true`
    /// para que se guarde.
    pub(crate) fn flush(&mut self, now_ms: i64) -> Option<WidgetEvent> {
        let day_changed = utc_day(now_ms) != self.published_day;
        if !self.chatters_dirty && !day_changed {
            return None;
        }
        self.chatters_dirty = false;
        Some(WidgetEvent::Chatters(self.top(now_ms)))
    }

    fn on_chat(
        &mut self,
        platform: Platform,
        message: &ChatMessage,
        now_ms: i64,
        reaction: &mut Reaction,
    ) {
        let is_command = is_command(&message.text, &self.chat.prefix);
        if let Some((name, args)) = parse_command(&self.chat.prefix, &message.text)
            && let Some(kind) = self.command_kind(name)
        {
            if self.may_command(kind, platform, message)
                && self.builtin_cooldowns.admit(
                    &self.chat,
                    kind.builtin(),
                    platform,
                    message.author_id.as_deref().unwrap_or_default(),
                    std::time::Instant::now(),
                )
            {
                log::info!("widgets: comando {kind:?} de {platform:?} atendido");
                self.run_command(kind, platform, message, args, now_ms, reaction);
            } else {
                log::info!(
                    "widgets: comando {kind:?} de {platform:?} ignorado; requiere {:?} o está filtrado",
                    self.widgets.minimum_role
                );
            }
            return;
        }
        if self.widgets.is_enabled(Widget::Chatters)
            && (!is_command || self.widgets.chatters.include_commands)
            && !is_ignored(&self.widgets.chatters.bot_users, message)
        {
            self.count_chatter(message, now_ms);
        }
        if !is_command && !message.emotes.is_empty() {
            self.on_emotes(platform, message, now_ms, reaction);
        }
    }

    // --- Emotes -----------------------------------------------------------------------------------

    fn on_emotes(
        &mut self,
        platform: Platform,
        message: &ChatMessage,
        now_ms: i64,
        reaction: &mut Reaction,
    ) {
        let emotes: Vec<EmoteRef> = message
            .emotes
            .iter()
            .map(|emote| EmoteRef::from_chat(platform, emote))
            .collect();
        self.last_emote = emotes.last().cloned();

        if self.widgets.is_enabled(Widget::EmoteCombo) {
            let timeout_ms = i64::try_from(self.widgets.combo.timeout_seconds)
                .unwrap_or(i64::MAX)
                .saturating_mul(1000);
            let slot = &mut self.combos[platform_index(platform)];
            for emote in &emotes {
                let continues = slot.as_ref().is_some_and(|run| {
                    run.emote_id == emote.id && now_ms.saturating_sub(run.last_ms) <= timeout_ms
                });
                let run = match slot {
                    Some(run) if continues => {
                        run.count = run.count.saturating_add(1);
                        run.last_ms = now_ms;
                        run
                    }
                    _ => slot.insert(ComboRun {
                        emote_id: emote.id.clone(),
                        count: 1,
                        last_ms: now_ms,
                    }),
                };
                if run.count >= self.widgets.combo.min_combo {
                    reaction.events.push(WidgetEvent::EmoteCombo(EmoteCombo {
                        emote: emote.clone(),
                        count: run.count,
                    }));
                }
            }
        }

        let enough = u32::try_from(emotes.len()).unwrap_or(u32::MAX) >= self.explosion.min_emotes;
        let spaced = self
            .last_burst_ms
            .is_none_or(|last| now_ms.saturating_sub(last) >= BURST_INTERVAL_MS);
        if self.widgets.is_enabled(Widget::EmoteExplosion)
            && self.explosion.platforms.contains(&platform)
            && enough
            && spaced
        {
            self.last_burst_ms = Some(now_ms);
            let mut burst = emotes;
            burst.truncate(MAX_BURST_EMOTES);
            reaction.events.push(WidgetEvent::EmoteBurst(EmoteBurst {
                emotes: burst,
                particles: self.explosion.particles,
            }));
        }
    }

    // --- Chatters ---------------------------------------------------------------------------------

    fn count_chatter(&mut self, message: &ChatMessage, now_ms: i64) {
        let today = utc_day(now_ms);
        let name = plain(&message.author.name);
        if name.is_empty() {
            return;
        }
        let index = match self
            .persistent
            .chatter_days
            .iter()
            .position(|day| day.utc_day == today)
        {
            Some(index) => index,
            None => {
                self.persistent.chatter_days.push(ChatterDay {
                    utc_day: today,
                    entries: Vec::new(),
                });
                self.persistent.chatter_days.len() - 1
            }
        };
        let entries = &mut self.persistent.chatter_days[index].entries;
        if let Some(entry) = entries
            .iter_mut()
            .find(|entry| entry.name.eq_ignore_ascii_case(&name))
        {
            entry.count = entry.count.saturating_add(1);
            entry.color = message.color.clone().or(entry.color.take());
            entry.roles = message.roles;
        } else if entries.len() < MAX_CHATTERS_PER_DAY {
            entries.push(ChatterCount {
                name,
                count: 1,
                color: message.color.clone(),
                roles: message.roles,
            });
        } else {
            return;
        }
        self.chatters_dirty = true;
    }

    /// El top del día en `now_ms`. Descarta los días que ya no se conservan.
    fn top(&mut self, now_ms: i64) -> TopChatters {
        let today = utc_day(now_ms);
        self.published_day = today;
        let keep = i64::from(self.widgets.chatters.retained_days);
        let before = self.persistent.chatter_days.len();
        self.persistent
            .chatter_days
            .retain(|day| day.utc_day > today.saturating_sub(keep));
        if self.persistent.chatter_days.len() != before {
            self.chatters_dirty = true;
        }
        let Some(day) = self
            .persistent
            .chatter_days
            .iter()
            .find(|day| day.utc_day == today)
        else {
            return TopChatters::default();
        };
        let total = day
            .entries
            .iter()
            .fold(0u64, |sum, entry| sum.saturating_add(entry.count));
        let mut entries = day.entries.clone();
        entries.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
        entries.truncate(self.widgets.chatters.top_count);
        TopChatters { entries, total }
    }

    // --- Comandos ---------------------------------------------------------------------------------

    fn command_kind(&self, name: &str) -> Option<CommandKind> {
        let name = name.to_lowercase();
        let widgets = &self.widgets;
        let table = [
            (&widgets.shoutout_command, CommandKind::Shoutout),
            (&widgets.combo_command, CommandKind::Combo),
            (&widgets.death_command, CommandKind::Deaths),
            (&widgets.score_command, CommandKind::Score),
            (&widgets.chatters_command, CommandKind::Chatters),
            (&widgets.timer_command, CommandKind::Timer),
            (&widgets.stopwatch_command, CommandKind::Stopwatch),
        ];
        table
            .into_iter()
            .find(|(command, kind)| {
                command.to_lowercase() == name
                    || invokes(&self.chat, kind.builtin(), command, &name)
            })
            .map(|(_, kind)| kind)
            .filter(|kind| self.widgets.is_enabled(kind.widget()))
    }

    /// Permisos y filtros de `[chat]`. El propio streamer siempre puede (decisión D9); los usuarios
    /// ignorados y las frases bloqueadas valen para todos.
    fn may_command(&self, kind: CommandKind, platform: Platform, message: &ChatMessage) -> bool {
        if is_ignored(&self.chat.ignored_users, message)
            || contains_any(&self.chat.blocked_phrases, &message.text.to_lowercase())
        {
            return false;
        }
        let role = self.widgets.minimum_role;
        permits(&self.chat, kind.builtin(), platform, message, role)
    }

    fn run_command(
        &mut self,
        kind: CommandKind,
        platform: Platform,
        message: &ChatMessage,
        args: &str,
        now_ms: i64,
        reaction: &mut Reaction,
    ) {
        match kind {
            CommandKind::Shoutout => self.shoutout(platform, args, reaction),
            CommandKind::Combo => self.test_combo(platform, message, reaction),
            CommandKind::Deaths => self.deaths(platform, args, reaction),
            CommandKind::Score => self.score(platform, args, reaction),
            CommandKind::Chatters => self.chatters(platform, args, now_ms, reaction),
            CommandKind::Timer => self.timer(args, now_ms, reaction),
            CommandKind::Stopwatch => self.stopwatch_command(args, now_ms, reaction),
        }
    }

    fn shoutout(&self, platform: Platform, args: &str, reaction: &mut Reaction) {
        let (target, name) = shoutout_target(platform, args);
        let Some(channel) = name
            .map(|word| word.trim_start_matches('@'))
            .filter(|word| valid_channel(word))
        else {
            log::debug!("widgets: shoutout sin un nombre de canal válido");
            return;
        };
        let link = match target {
            Platform::Kick => format!("https://kick.com/{channel}"),
            Platform::Twitch => format!("https://www.twitch.tv/{channel}"),
            Platform::YouTube => format!("https://www.youtube.com/@{channel}"),
        };
        reaction.events.push(WidgetEvent::Shoutout(Shoutout {
            channel: channel.to_owned(),
            avatar: None,
            link: link.clone(),
        }));
        let text = fill(&self.widgets.shoutout_response, channel, &link);
        self.reply(platform, text, reaction);
    }

    fn test_combo(&self, platform: Platform, message: &ChatMessage, reaction: &mut Reaction) {
        let emote = message
            .emotes
            .first()
            .map(|emote| EmoteRef::from_chat(platform, emote))
            .or_else(|| self.last_emote.clone());
        let Some(emote) = emote else {
            log::debug!("widgets: combo de prueba sin ningún emote conocido");
            return;
        };
        reaction.events.push(WidgetEvent::EmoteCombo(EmoteCombo {
            emote,
            count: self.widgets.combo.min_combo,
        }));
    }

    fn deaths(&mut self, platform: Platform, args: &str, reaction: &mut Reaction) {
        let current = self.persistent.deaths;
        let next = match parse_counter(args) {
            Some(CounterOp::Query) => {
                self.reply(platform, format!("Muertes: {current}"), reaction);
                return;
            }
            Some(CounterOp::Add(n)) => current.saturating_add(n).min(MAX_COUNTER),
            Some(CounterOp::Sub(n)) => current.saturating_sub(n),
            Some(CounterOp::Set(n)) => n,
            Some(CounterOp::Reset) => 0,
            None => return,
        };
        self.persistent.deaths = next;
        reaction
            .events
            .push(WidgetEvent::DeathCounter(DeathCounter { count: next }));
        reaction.save = true;
        self.reply(platform, format!("Muertes: {next}"), reaction);
    }

    fn score(&mut self, platform: Platform, args: &str, reaction: &mut Reaction) {
        let words: Vec<String> = args.split_whitespace().map(str::to_lowercase).collect();
        let first = words.first().map(String::as_str).unwrap_or("");
        let amount = words
            .get(1)
            .map_or(Some(1), |word| word.parse::<u64>().ok());
        let mut score = self.persistent.score;
        match (first, amount) {
            ("", _) => {
                self.reply(platform, score_text(score), reaction);
                return;
            }
            ("win" | "victoria" | "v" | "w", Some(n)) => {
                score.wins = score.wins.saturating_add(n).min(MAX_COUNTER);
            }
            ("loss" | "lose" | "derrota" | "d" | "l", Some(n)) => {
                score.losses = score.losses.saturating_add(n).min(MAX_COUNTER);
            }
            ("reset" | "reiniciar", _) => score = Score::default(),
            ("set" | "fijar", _) => {
                let wins = words.get(1).and_then(|word| word.parse::<u64>().ok());
                let losses = words.get(2).and_then(|word| word.parse::<u64>().ok());
                match (wins, losses) {
                    (Some(wins), Some(losses)) if wins <= MAX_COUNTER && losses <= MAX_COUNTER => {
                        score = Score { wins, losses };
                    }
                    _ => return,
                }
            }
            _ => return,
        }
        self.persistent.score = score;
        reaction.events.push(WidgetEvent::Score(score));
        reaction.save = true;
        self.reply(platform, score_text(score), reaction);
    }

    fn chatters(&mut self, platform: Platform, args: &str, now_ms: i64, reaction: &mut Reaction) {
        let word = args.split_whitespace().next().unwrap_or("").to_lowercase();
        if matches!(word.as_str(), "reset" | "reiniciar") {
            let today = utc_day(now_ms);
            self.persistent
                .chatter_days
                .retain(|day| day.utc_day != today);
            self.chatters_dirty = false;
            reaction
                .events
                .push(WidgetEvent::Chatters(self.top(now_ms)));
            reaction.save = true;
            self.reply(platform, "Top de chatters reiniciado".to_owned(), reaction);
            return;
        }
        let top = self.top(now_ms);
        let text = if top.entries.is_empty() {
            "Todavía no hay chatters hoy".to_owned()
        } else {
            let list: Vec<String> = top
                .entries
                .iter()
                .enumerate()
                .map(|(i, entry)| format!("{}. {} ({})", i + 1, entry.name, entry.count))
                .collect();
            format!("Top chatters de hoy: {}", list.join(", "))
        };
        self.reply(platform, text, reaction);
    }

    fn timer(&mut self, args: &str, now_ms: i64, reaction: &mut Reaction) {
        let word = args.split_whitespace().next().unwrap_or("").to_lowercase();
        let result = match word.as_str() {
            "" => return,
            "pause" | "pausa" => self.countdown.pause(now_ms),
            "resume" | "reanudar" | "continuar" => self.countdown.resume(now_ms),
            "stop" | "parar" | "detener" => {
                self.countdown.stop();
                Ok(())
            }
            other => match parse_duration_ms(other).and_then(|_| spoken_duration_ms(args)) {
                Some(duration) => self.countdown.start(duration, now_ms),
                None => return,
            },
        };
        match result {
            Ok(()) => reaction
                .events
                .push(WidgetEvent::Timer(self.countdown.snapshot(now_ms))),
            Err(error) => log::debug!("widgets: el temporizador no puede hacerlo: {error}"),
        }
    }

    fn stopwatch_command(&mut self, args: &str, now_ms: i64, reaction: &mut Reaction) {
        let word = args.split_whitespace().next().unwrap_or("").to_lowercase();
        let result = match word.as_str() {
            // Sin nada detrás, arranca, pausa o continúa según cómo esté.
            "" => match self.stopwatch.snapshot().phase {
                ClockPhase::Running => self.stopwatch.pause(now_ms),
                ClockPhase::Paused => self.stopwatch.resume(now_ms),
                _ => self.stopwatch.start(now_ms),
            },
            "start" | "iniciar" => self.stopwatch.start(now_ms),
            "pause" | "pausa" | "stop" | "parar" => self.stopwatch.pause(now_ms),
            "resume" | "reanudar" | "continuar" => self.stopwatch.resume(now_ms),
            "reset" | "reiniciar" => {
                self.stopwatch.reset();
                Ok(())
            }
            _ => return,
        };
        match result {
            Ok(()) => reaction
                .events
                .push(WidgetEvent::Stopwatch(self.stopwatch.snapshot())),
            Err(error) => log::debug!("widgets: el cronómetro no puede hacerlo: {error}"),
        }
    }

    /// Encola una respuesta al chat de la plataforma de origen. Una respuesta que parezca un comando
    /// se descarta: volvería a entrar por el eco del propio envío.
    fn reply(&self, platform: Platform, text: String, reaction: &mut Reaction) {
        if parse_command(&self.chat.prefix, &text).is_some() {
            log::warn!("widgets: se descartó una respuesta que empieza con el prefijo de comandos");
            return;
        }
        reaction.replies.push(ChatResponse {
            platforms: vec![platform],
            text,
        });
    }
}

impl CommandKind {
    fn builtin(self) -> BuiltinCommand {
        match self {
            Self::Shoutout => BuiltinCommand::Shoutout,
            Self::Combo => BuiltinCommand::Combo,
            Self::Deaths => BuiltinCommand::Deaths,
            Self::Score => BuiltinCommand::Score,
            Self::Chatters => BuiltinCommand::Chatters,
            Self::Timer => BuiltinCommand::Timer,
            Self::Stopwatch => BuiltinCommand::Stopwatch,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CommandKind {
    Shoutout,
    Combo,
    Deaths,
    Score,
    Chatters,
    Timer,
    Stopwatch,
}

impl CommandKind {
    /// Widget que hay que tener activo para usar el comando.
    fn widget(self) -> Widget {
        match self {
            Self::Shoutout => Widget::Shoutout,
            Self::Combo => Widget::EmoteCombo,
            Self::Deaths => Widget::Deaths,
            Self::Score => Widget::Score,
            Self::Chatters => Widget::Chatters,
            Self::Timer => Widget::Timer,
            Self::Stopwatch => Widget::Stopwatch,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum CounterOp {
    Query,
    Add(u64),
    Sub(u64),
    Set(u64),
    Reset,
}

/// Interpreta los argumentos del contador de muertes: `` (consulta), `+`, `+3`, `-`, `-3`, `add [n]`,
/// `sub [n]`, `set <n>` y `reset`. Lo que no se entiende devuelve `None` y no cambia nada.
fn parse_counter(args: &str) -> Option<CounterOp> {
    let words: Vec<String> = args.split_whitespace().map(str::to_lowercase).collect();
    let Some(first) = words.first() else {
        return Some(CounterOp::Query);
    };
    // Un número opcional: sin él vale `default`; con él debe ser un entero dentro del tope.
    let number = |text: Option<&str>, default: Option<u64>| match text {
        Some(text) => text.parse::<u64>().ok().filter(|n| *n <= MAX_COUNTER),
        None => default,
    };
    let second = words.get(1).map(String::as_str);
    match first.as_str() {
        "reset" | "reiniciar" => Some(CounterOp::Reset),
        "add" | "sumar" => number(second, Some(1)).map(CounterOp::Add),
        "sub" | "restar" => number(second, Some(1)).map(CounterOp::Sub),
        "set" | "fijar" => number(second, None).map(CounterOp::Set),
        word => {
            let (sign, rest) = word.split_at_checked(1)?;
            let amount = number((!rest.is_empty()).then_some(rest), Some(1));
            match sign {
                "+" => amount.map(CounterOp::Add),
                "-" => amount.map(CounterOp::Sub),
                _ => None,
            }
        }
    }
}

fn score_text(score: Score) -> String {
    format!(
        "Marcador: {} victorias - {} derrotas",
        score.wins, score.losses
    )
}

/// `parse_duration_ms` de la primera palabra, admitiendo la unidad aparte (`5 min`).
fn spoken_duration_ms(args: &str) -> Option<u64> {
    let mut words = args.split_whitespace();
    let first = words.next()?.to_lowercase();
    let unit = match words.next().map(str::to_lowercase).as_deref() {
        Some("h" | "hora" | "horas") => "h",
        Some("m" | "min" | "minuto" | "minutos") => "m",
        Some("s" | "seg" | "segundo" | "segundos") => "s",
        _ => "",
    };
    if first.bytes().all(|b| b.is_ascii_digit()) {
        parse_duration_ms(&format!("{first}{unit}"))
    } else {
        parse_duration_ms(&first)
    }
}

/// Duración de un temporizador: segundos sueltos (`90`), unidades (`5m`, `1h30m`, `2m30s`) o `m:s` y
/// `h:m:s`. Nada de cero ni de más de un día.
fn parse_duration_ms(text: &str) -> Option<u64> {
    if text.is_empty() {
        return None;
    }
    let seconds = if text.contains(':') {
        let parts: Vec<u64> = text
            .split(':')
            .map(|part| part.parse::<u64>().ok())
            .collect::<Option<_>>()?;
        match parts.as_slice() {
            [m, s] if *s < 60 => m.checked_mul(60)?.checked_add(*s)?,
            [h, m, s] if *m < 60 && *s < 60 => h
                .checked_mul(3600)?
                .checked_add(m.checked_mul(60)?)?
                .checked_add(*s)?,
            _ => return None,
        }
    } else if text.bytes().all(|b| b.is_ascii_digit()) && !text.is_empty() {
        text.parse::<u64>().ok()?
    } else {
        let mut total = 0u64;
        let mut digits = String::new();
        for c in text.chars() {
            if c.is_ascii_digit() {
                digits.push(c);
                continue;
            }
            let unit = match c {
                'h' => 3600,
                'm' => 60,
                's' => 1,
                _ => return None,
            };
            let value: u64 = digits.parse().ok()?;
            digits.clear();
            total = total.checked_add(value.checked_mul(unit)?)?;
        }
        if !digits.is_empty() {
            return None;
        }
        total
    };
    let ms = seconds.checked_mul(1000)?;
    (ms <= MAX_TIMER_MS).then_some(ms)
}

/// Un nombre de canal que se puede poner en un enlace sin escapar nada.
fn valid_channel(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_CHANNEL_LEN
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// La plataforma del canal saludado y su nombre: `kick nombre` o `twitch nombre` la eligen; un nombre solo es un
/// canal de `origin`.
fn shoutout_target(origin: Platform, args: &str) -> (Platform, Option<&str>) {
    let mut words = args.split_whitespace();
    let first = words.next();
    let chosen = match first {
        Some(word) if word.eq_ignore_ascii_case("kick") => Some(Platform::Kick),
        Some(word) if word.eq_ignore_ascii_case("twitch") => Some(Platform::Twitch),
        _ => None,
    };
    match (chosen, words.next()) {
        (Some(platform), Some(name)) => (platform, Some(name)),
        _ => (origin, first),
    }
}

/// Sustituye `{channel}` y `{link}` en una sola pasada.
fn fill(template: &str, channel: &str, link: &str) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let tail = &rest[open..];
        let (value, len) = if tail.starts_with("{channel}") {
            (channel, 9)
        } else if tail.starts_with("{link}") {
            (link, 6)
        } else {
            ("{", 1)
        };
        out.push_str(value);
        rest = &tail[len..];
    }
    out.push_str(rest);
    out.trim().to_owned()
}

fn utc_day(now_ms: i64) -> i64 {
    now_ms.div_euclid(DAY_MS)
}

fn platform_index(platform: Platform) -> usize {
    match platform {
        Platform::Kick => 0,
        Platform::Twitch => 1,
        Platform::YouTube => 2,
    }
}

fn now_ms() -> i64 {
    Timestamp::from(SystemTime::now()).as_unix_ms()
}

/// El consumidor de widgets en marcha. Al soltarlo, detiene su tarea.
pub(crate) struct WidgetService {
    task: JoinHandle<()>,
}

impl WidgetService {
    /// Lee el estado guardado, publica los estados iniciales y suscribe `widgets` al bus.
    ///
    /// Si el almacén no se puede leer se avisa y los widgets arrancan en blanco **sin guardar nada** en
    /// esta sesión: sobrescribir un archivo que no se pudo leer perdería lo que haya en él.
    pub(crate) fn start(
        runtime: &Handle,
        bus: &EventBus,
        publisher: Arc<dyn OverlayPublisher>,
        store: Arc<dyn WidgetStateStore>,
        chat: ChatHandle,
        settings: &Settings,
        channels: WidgetChannels,
    ) -> Self {
        let WidgetChannels { rules, mut live } = channels;
        let (persistent, persist) = match store.load() {
            Ok(state) => (state, true),
            Err(error) => {
                log::warn!(
                    "widgets: {error}; arrancan en blanco y no se guardará nada en esta sesión"
                );
                (WidgetPersistentState::default(), false)
            }
        };
        let start_ms = now_ms();
        let mut state = WidgetState::new(settings, persistent, start_ms);
        for event in state.initial_events(start_ms) {
            publish(publisher.as_ref(), event);
        }
        let mut receiver = bus.subscribe("widgets", QUEUE_CAPACITY);
        let replies = runtime.clone();
        let task = runtime.spawn(async move {
            let mut tick = tokio::time::interval(FLUSH_INTERVAL);
            tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
            let mut save_failing = false;
            let mut live_open = true;
            loop {
                tokio::select! {
                    event = receiver.recv() => {
                        let Some(event) = event else { break };
                        state.chat.builtins.clone_from(&rules.borrow().builtins);
                        let reaction = state.handle(&event, event.received_at.as_unix_ms());
                        for widget_event in reaction.events {
                            publish(publisher.as_ref(), widget_event);
                        }
                        for response in reaction.replies {
                            let chat = chat.clone();
                            replies.spawn(async move {
                                for result in chat.send_async(&response.platforms, &response.text).await {
                                    if let Err(error) = result.outcome {
                                        log::warn!(
                                            "widgets: no se pudo responder en {:?}: {error}",
                                            result.platform
                                        );
                                    }
                                }
                            });
                        }
                        if reaction.save && persist {
                            save(store.as_ref(), &state, &mut save_failing);
                        }
                    }
                    changed = live.changed(), if live_open => {
                        // Con el emisor cerrado no habrá más cambios; el bus se sigue atendiendo.
                        if changed.is_err() {
                            live_open = false;
                            continue;
                        }
                        let settings = live.borrow_and_update().clone();
                        for event in state.reconfigure(settings) {
                            publish(publisher.as_ref(), event);
                        }
                    }
                    _ = tick.tick() => {
                        if let Some(top) = state.flush(now_ms()) {
                            publish(publisher.as_ref(), top);
                            if persist {
                                save(store.as_ref(), &state, &mut save_failing);
                            }
                        }
                    }
                }
            }
        });
        Self { task }
    }
}

impl Drop for WidgetService {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn publish(publisher: &dyn OverlayPublisher, event: WidgetEvent) {
    if let Err(error) = publisher.publish(OverlayEvent::Widget(event)) {
        log::debug!("overlay: no se pudo publicar el estado de un widget: {error}");
    }
}

/// Guarda el estado duradero. Un fallo se avisa una vez por racha, no en cada intento.
fn save(store: &dyn WidgetStateStore, state: &WidgetState, failing: &mut bool) {
    match store.save(state.persistent()) {
        Ok(()) => *failing = false,
        Err(error) => {
            if !*failing {
                log::warn!("widgets: {error}");
            }
            *failing = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::SenderRegistry;
    use std::sync::Mutex;
    use syon_app::{
        ChatSender, ChatText, ChatUserFilter, ClockPhase, MinimumChatRole, OverlayError,
        SendFuture, SentMessage, WidgetStateError,
    };
    use syon_domain::{
        ChatEmote, ChatRoles, MessageId, PinnedMessage, PollOption, PollSnapshot, User,
    };
    use tokio::runtime::Runtime;

    /// 2023-11-14 22:13:20 UTC, a 1 h 46 min del final de su día UTC.
    const T0: i64 = 1_700_000_000_000;
    const NEXT_DAY: i64 = 1_700_006_400_000;

    fn settings() -> Settings {
        let mut settings = Settings::default();
        settings.overlay.widgets.enabled = Widget::ALL.to_vec();
        settings
    }

    fn state_with(settings: &Settings) -> WidgetState {
        WidgetState::new(settings, WidgetPersistentState::default(), T0)
    }

    fn state() -> WidgetState {
        state_with(&settings())
    }

    fn mod_roles() -> ChatRoles {
        ChatRoles {
            moderator: true,
            ..ChatRoles::default()
        }
    }

    fn message(author: &str, text: &str, roles: ChatRoles) -> ChatMessage {
        ChatMessage {
            id: MessageId::new("m"),
            author: User::new(author),
            author_id: Some(format!("id-{author}")),
            roles,
            is_self: Some(false),
            text: text.to_owned(),
            emotes: Vec::new(),
            color: None,
        }
    }

    fn with_emotes(mut message: ChatMessage, emotes: &[&str]) -> ChatMessage {
        let mut text = String::new();
        for (i, name) in emotes.iter().enumerate() {
            let start = text.len();
            text.push_str(name);
            message.emotes.push(ChatEmote {
                id: format!("e-{name}"),
                text: (*name).to_owned(),
                start,
                end: start + name.len(),
            });
            if i + 1 < emotes.len() {
                text.push(' ');
            }
        }
        message.text = text;
        message
    }

    fn chat_event(platform: Platform, message: ChatMessage) -> Event {
        Event {
            platform,
            received_at: Timestamp::from_unix_ms(T0),
            kind: EventKind::Chat(message),
        }
    }

    fn run(
        state: &mut WidgetState,
        platform: Platform,
        message: ChatMessage,
        now: i64,
    ) -> Reaction {
        state.handle(&chat_event(platform, message), now)
    }

    fn command(state: &mut WidgetState, text: &str) -> Reaction {
        run(state, Platform::Kick, message("Mod", text, mod_roles()), T0)
    }

    #[test]
    fn initial_events_show_every_widget_enabled_or_not_and_the_counters() {
        let mut settings = settings();
        settings.overlay.widgets.enabled = vec![Widget::Deaths, Widget::Clock];
        let mut state = state_with(&settings);
        let events = state.initial_events(T0);

        let visibility: Vec<(Widget, bool)> = events
            .iter()
            .filter_map(|e| match e {
                WidgetEvent::Visibility { widget, visible } => Some((*widget, *visible)),
                _ => None,
            })
            .collect();
        assert_eq!(visibility.len(), 11);
        assert!(visibility.contains(&(Widget::Deaths, true)));
        assert!(visibility.contains(&(Widget::Clock, true)));
        assert!(visibility.contains(&(Widget::Score, false)));
        assert!(events.contains(&WidgetEvent::DeathCounter(DeathCounter { count: 0 })));
        assert!(events.contains(&WidgetEvent::Score(Score::default())));
    }

    #[test]
    fn death_counter_adds_subtracts_sets_resets_and_queries() {
        let mut state = state();
        let r = command(&mut state, "!death +");
        assert_eq!(
            r.events,
            [WidgetEvent::DeathCounter(DeathCounter { count: 1 })]
        );
        assert!(r.save);
        assert_eq!(r.replies[0].text, "Muertes: 1");
        assert_eq!(r.replies[0].platforms, [Platform::Kick]);

        command(&mut state, "!death +4");
        assert_eq!(state.persistent().deaths, 5);
        command(&mut state, "!death add 2");
        assert_eq!(state.persistent().deaths, 7);
        command(&mut state, "!death -3");
        assert_eq!(state.persistent().deaths, 4);
        command(&mut state, "!death sub");
        assert_eq!(state.persistent().deaths, 3);
        command(&mut state, "!death restar 100");
        assert_eq!(state.persistent().deaths, 0, "no baja de cero");
        command(&mut state, "!death set 42");
        assert_eq!(state.persistent().deaths, 42);

        let query = command(&mut state, "!death");
        assert!(query.events.is_empty() && !query.save);
        assert_eq!(query.replies[0].text, "Muertes: 42");

        command(&mut state, "!death reset");
        assert_eq!(state.persistent().deaths, 0);
    }

    #[test]
    fn invalid_counter_arguments_change_nothing() {
        let mut state = state();
        command(&mut state, "!death set 5");
        for text in [
            "!death set",
            "!death set abc",
            "!death +x",
            "!death hola",
            "!death set 99999999999",
            "!death add -1",
        ] {
            let r = command(&mut state, text);
            assert_eq!(r, Reaction::default(), "{text}");
        }
        assert_eq!(state.persistent().deaths, 5);
    }

    #[test]
    fn commands_need_the_minimum_role_but_the_streamers_own_messages_always_pass() {
        let mut state = state();
        let viewer = message("Ana", "!death +", ChatRoles::default());
        assert_eq!(
            run(&mut state, Platform::Kick, viewer, T0),
            Reaction::default()
        );

        let mut own = message("Yo", "!death +", ChatRoles::default());
        own.is_self = Some(true);
        let r = run(&mut state, Platform::Twitch, own, T0);
        assert_eq!(r.replies[0].platforms, [Platform::Twitch]);
        assert_eq!(state.persistent().deaths, 1);

        let mut unknown = message("Ana", "!death +", ChatRoles::default());
        unknown.is_self = None;
        assert_eq!(
            run(&mut state, Platform::Kick, unknown, T0),
            Reaction::default()
        );

        let streamer = ChatRoles {
            broadcaster: true,
            ..ChatRoles::default()
        };
        let r = run(
            &mut state,
            Platform::Kick,
            message("Dueña", "!death +", streamer),
            T0,
        );
        assert!(r.save);
        assert_eq!(state.persistent().deaths, 2);
    }

    #[test]
    fn a_configured_minimum_role_applies() {
        let mut settings = settings();
        settings.overlay.widgets.minimum_role = MinimumChatRole::Everyone;
        let mut state = state_with(&settings);
        let r = run(
            &mut state,
            Platform::Kick,
            message("Ana", "!death +", ChatRoles::default()),
            T0,
        );
        assert!(r.save);
    }

    #[test]
    fn ignored_users_blocked_phrases_and_disabled_widgets_stop_the_command() {
        let mut settings = settings();
        settings.chat.ignored_users = vec![ChatUserFilter {
            author_id: None,
            name: Some("Mod".to_owned()),
        }];
        let mut state = state_with(&settings);
        assert_eq!(command(&mut state, "!death +"), Reaction::default());

        let mut settings = self::settings();
        settings.chat.blocked_phrases = vec!["spam".to_owned()];
        let mut state = state_with(&settings);
        assert_eq!(command(&mut state, "!death + SPAM"), Reaction::default());
        assert!(command(&mut state, "!death +").save);

        let mut settings = self::settings();
        settings.overlay.widgets.enabled = vec![Widget::Score];
        let mut state = state_with(&settings);
        assert_eq!(command(&mut state, "!death +"), Reaction::default());
        assert!(command(&mut state, "!score win").save);
    }

    #[test]
    fn command_names_ignore_case_and_use_the_configured_prefix() {
        let mut settings = settings();
        settings.chat.prefix = "?".to_owned();
        settings.overlay.widgets.death_command = "Muerte".to_owned();
        let mut state = state_with(&settings);
        assert_eq!(command(&mut state, "!muerte +"), Reaction::default());
        assert!(command(&mut state, "?MUERTE +").save);
    }

    #[test]
    fn score_wins_losses_set_reset_and_query() {
        let mut state = state();
        command(&mut state, "!score win");
        command(&mut state, "!score victoria 2");
        command(&mut state, "!score loss");
        assert_eq!(state.persistent().score, Score { wins: 3, losses: 1 });
        let q = command(&mut state, "!score");
        assert_eq!(q.replies[0].text, "Marcador: 3 victorias - 1 derrotas");
        assert!(!q.save);

        command(&mut state, "!score set 10 4");
        assert_eq!(
            state.persistent().score,
            Score {
                wins: 10,
                losses: 4
            }
        );
        assert_eq!(command(&mut state, "!score set 10"), Reaction::default());
        assert_eq!(command(&mut state, "!score win x"), Reaction::default());
        command(&mut state, "!score reset");
        assert_eq!(state.persistent().score, Score::default());
    }

    #[test]
    fn shoutout_links_the_channel_replies_and_rejects_unsafe_names() {
        let mut state = state();
        let r = command(&mut state, "!shoutout @Canal_1 y más");
        let WidgetEvent::Shoutout(shoutout) = &r.events[0] else {
            panic!("se esperaba un shoutout");
        };
        assert_eq!(shoutout.channel, "Canal_1");
        assert_eq!(shoutout.link, "https://kick.com/Canal_1");
        assert_eq!(shoutout.avatar, None);
        assert_eq!(
            r.replies[0].text,
            "Pasen por el canal de Canal_1: https://kick.com/Canal_1"
        );

        let twitch = run(
            &mut state,
            Platform::Twitch,
            message("Mod", "!shoutout abc", mod_roles()),
            T0,
        );
        let WidgetEvent::Shoutout(shoutout) = &twitch.events[0] else {
            panic!("se esperaba un shoutout");
        };
        assert_eq!(shoutout.link, "https://www.twitch.tv/abc");

        for text in [
            "!shoutout",
            "!shoutout a/b",
            "!shoutout a?b=c",
            "!shoutout <script>",
            "!shoutout @",
            "!shoutout aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        ] {
            assert_eq!(command(&mut state, text), Reaction::default(), "{text}");
        }
    }

    #[test]
    fn a_reply_that_looks_like_a_command_is_never_sent() {
        let mut settings = settings();
        settings.overlay.widgets.shoutout_response = "!so {channel}".to_owned();
        let mut state = state_with(&settings);
        let r = command(&mut state, "!shoutout abc");
        assert_eq!(r.events.len(), 1, "la pantalla sí lo muestra");
        assert!(r.replies.is_empty(), "pero no se responde en el chat");
    }

    #[test]
    fn the_template_is_filled_in_one_pass() {
        assert_eq!(fill("{channel} {link} {x}", "{link}", "u"), "{link} u {x}");
    }

    #[test]
    fn timer_start_pause_resume_stop_with_absolute_instants() {
        let mut state = state();
        let r = command(&mut state, "!timer 5m");
        let [WidgetEvent::Timer(clock)] = r.events.as_slice() else {
            panic!("se esperaba el temporizador");
        };
        assert_eq!(clock.phase, ClockPhase::Running);
        assert_eq!(clock.ends_at_ms, Some(T0 + 300_000));

        let r = run(
            &mut state,
            Platform::Kick,
            message("Mod", "!timer pause", mod_roles()),
            T0 + 60_000,
        );
        let [WidgetEvent::Timer(clock)] = r.events.as_slice() else {
            panic!("se esperaba el temporizador");
        };
        assert_eq!(
            (clock.phase, clock.frozen_ms),
            (ClockPhase::Paused, 240_000)
        );

        let r = run(
            &mut state,
            Platform::Kick,
            message("Mod", "!timer resume", mod_roles()),
            T0 + 100_000,
        );
        let [WidgetEvent::Timer(clock)] = r.events.as_slice() else {
            panic!("se esperaba el temporizador");
        };
        assert_eq!(clock.ends_at_ms, Some(T0 + 340_000));

        let r = command(&mut state, "!timer stop");
        let [WidgetEvent::Timer(clock)] = r.events.as_slice() else {
            panic!("se esperaba el temporizador");
        };
        assert_eq!(clock.phase, ClockPhase::Idle);
    }

    #[test]
    fn timer_errors_publish_nothing() {
        let mut state = state();
        for text in [
            "!timer",
            "!timer pause",
            "!timer resume",
            "!timer 0",
            "!timer abc",
            "!timer 25h",
            "!timer 5x",
        ] {
            assert_eq!(command(&mut state, text), Reaction::default(), "{text}");
        }
    }

    #[test]
    fn duration_formats() {
        for (text, ms) in [
            ("90", Some(90_000)),
            ("5m", Some(300_000)),
            ("1h30m", Some(5_400_000)),
            ("2m30s", Some(150_000)),
            ("1:30", Some(90_000)),
            ("1:02:03", Some(3_723_000)),
            ("24h", Some(86_400_000)),
            ("24h1s", None),
            ("1:75", None),
            ("1:2:3:4", None),
            ("m", None),
            ("5", Some(5_000)),
            ("5m3", None),
            ("", None),
            ("99999999999999999999", None),
        ] {
            assert_eq!(parse_duration_ms(text), ms, "{text:?}");
        }
    }

    #[test]
    fn stopwatch_commands() {
        let mut state = state();
        let r = command(&mut state, "!cronometro start");
        let [WidgetEvent::Stopwatch(clock)] = r.events.as_slice() else {
            panic!("se esperaba el cronómetro");
        };
        assert_eq!(clock.phase, ClockPhase::Running);
        assert_eq!(
            command(&mut state, "!cronometro start"),
            Reaction::default()
        );

        let r = run(
            &mut state,
            Platform::Kick,
            message("Mod", "!cronometro pausa", mod_roles()),
            T0 + 5_000,
        );
        let [WidgetEvent::Stopwatch(clock)] = r.events.as_slice() else {
            panic!("se esperaba el cronómetro");
        };
        assert_eq!((clock.phase, clock.frozen_ms), (ClockPhase::Paused, 5_000));
        command(&mut state, "!cronometro reset");
        assert_eq!(
            state.stopwatch.snapshot().phase,
            ClockPhase::Idle,
            "reiniciar lo deja parado"
        );
    }

    fn say(state: &mut WidgetState, who: &str, text: &str, now: i64) {
        run(
            state,
            Platform::Kick,
            message(who, text, ChatRoles::default()),
            now,
        );
    }

    fn flushed(state: &mut WidgetState, now: i64) -> TopChatters {
        match state.flush(now) {
            Some(WidgetEvent::Chatters(top)) => top,
            other => panic!("se esperaba el top, no {other:?}"),
        }
    }

    #[test]
    fn chatters_are_counted_ordered_and_flushed_once() {
        let mut state = state();
        assert!(
            state.flush(T0).is_none(),
            "sin mensajes no hay nada que publicar"
        );
        for _ in 0..3 {
            say(&mut state, "Ana", "hola", T0);
        }
        say(&mut state, "ANA", "otra", T0);
        say(&mut state, "Beto", "hola", T0);
        say(&mut state, "Cami", "hola", T0);

        let top = flushed(&mut state, T0);
        assert_eq!(top.total, 6);
        let names: Vec<(&str, u64)> = top
            .entries
            .iter()
            .map(|e| (e.name.as_str(), e.count))
            .collect();
        assert_eq!(names, [("Ana", 4), ("Beto", 1), ("Cami", 1)]);
        assert!(state.flush(T0).is_none(), "ya se publicó");
    }

    #[test]
    fn the_top_is_limited_to_the_configured_count() {
        let mut settings = settings();
        settings.overlay.widgets.chatters.top_count = 2;
        let mut state = state_with(&settings);
        for who in ["A", "B", "C", "D"] {
            say(&mut state, who, "x", T0);
        }
        let top = flushed(&mut state, T0);
        assert_eq!(top.entries.len(), 2);
        assert_eq!(top.total, 4, "el total cuenta a todos");
    }

    #[test]
    fn commands_and_bots_are_excluded_unless_configured() {
        let mut settings = settings();
        settings.overlay.widgets.chatters.bot_users = vec![ChatUserFilter {
            author_id: None,
            name: Some("Bot".to_owned()),
        }];
        let mut state = state_with(&settings);
        say(&mut state, "Ana", "!otro comando", T0);
        say(&mut state, "Bot", "hola", T0);
        say(&mut state, "Ana", "! no es comando", T0);
        say(&mut state, "Ana", "!death +", T0);
        let top = flushed(&mut state, T0);
        assert_eq!(
            top.total, 1,
            "solo el mensaje que no es comando de alguien que no es bot"
        );

        let mut settings = self::settings();
        settings.overlay.widgets.chatters.include_commands = true;
        let mut state = state_with(&settings);
        say(&mut state, "Ana", "!otro comando", T0);
        assert_eq!(flushed(&mut state, T0).total, 1);
    }

    #[test]
    fn a_widget_command_is_not_counted_as_a_chat_message() {
        let mut state = state();
        command(&mut state, "!death +");
        assert!(state.flush(T0).is_none());
    }

    #[test]
    fn chatters_roll_over_at_utc_midnight_and_keep_seven_days() {
        let mut state = state();
        say(&mut state, "Ana", "hola", T0);
        assert_eq!(flushed(&mut state, T0).total, 1);

        // Pasada la medianoche UTC el día nuevo empieza vacío, sin que llegue ningún mensaje.
        let after = flushed(&mut state, NEXT_DAY);
        assert_eq!(after, TopChatters::default());
        say(&mut state, "Beto", "hola", NEXT_DAY);
        assert_eq!(flushed(&mut state, NEXT_DAY).total, 1);
        assert_eq!(
            state.persistent().chatter_days.len(),
            2,
            "el de ayer se conserva"
        );

        for day in 2..=8 {
            let now = T0 + day * DAY_MS;
            say(&mut state, "Ana", "hola", now);
            flushed(&mut state, now);
        }
        let days: Vec<i64> = state
            .persistent()
            .chatter_days
            .iter()
            .map(|d| d.utc_day)
            .collect();
        assert_eq!(days.len(), 7);
        assert!(!days.contains(&utc_day(T0)), "el más viejo caducó");
    }

    #[test]
    fn chatter_reset_clears_only_today() {
        let mut state = state();
        say(&mut state, "Ana", "hola", T0 - DAY_MS);
        say(&mut state, "Ana", "hola", T0);
        let r = command(&mut state, "!topchatters reset");
        assert_eq!(r.events, [WidgetEvent::Chatters(TopChatters::default())]);
        assert!(r.save);
        assert_eq!(state.persistent().chatter_days.len(), 1);
        assert!(state.flush(T0).is_none());
    }

    #[test]
    fn chatter_query_replies_with_a_single_line() {
        let mut state = state();
        let empty = command(&mut state, "!topchatters");
        assert_eq!(empty.replies[0].text, "Todavía no hay chatters hoy");
        say(&mut state, "Ana\nBot", "x", T0);
        say(&mut state, "Ana\nBot", "x", T0);
        say(&mut state, "Beto", "x", T0);
        let r = command(&mut state, "!topchatters");
        assert_eq!(
            r.replies[0].text,
            "Top chatters de hoy: 1. Ana Bot (2), 2. Beto (1)"
        );
        assert!(!r.save && r.events.is_empty());
    }

    #[test]
    fn chatters_per_day_are_bounded() {
        let mut state = state();
        for n in 0..MAX_CHATTERS_PER_DAY + 10 {
            say(&mut state, &format!("u{n}"), "x", T0);
        }
        let today = &state.persistent().chatter_days[0];
        assert_eq!(today.entries.len(), MAX_CHATTERS_PER_DAY);
    }

    fn combos(reaction: &Reaction) -> Vec<u32> {
        reaction
            .events
            .iter()
            .filter_map(|e| match e {
                WidgetEvent::EmoteCombo(c) => Some(c.count),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_combo_starts_at_the_minimum_and_grows() {
        let mut state = state();
        let mut seen = Vec::new();
        for n in 0..5 {
            let m = with_emotes(message("Ana", "", ChatRoles::default()), &["Kappa"]);
            seen.push(combos(&run(&mut state, Platform::Twitch, m, T0 + n * 1000)));
        }
        assert_eq!(seen, [vec![], vec![], vec![3], vec![4], vec![5]]);
    }

    #[test]
    fn a_combo_resets_on_another_emote_a_timeout_or_another_platform() {
        let mut state = state();
        let kappa = || with_emotes(message("Ana", "", ChatRoles::default()), &["Kappa"]);
        let pog = || with_emotes(message("Ana", "", ChatRoles::default()), &["Pog"]);
        run(&mut state, Platform::Twitch, kappa(), T0);
        run(&mut state, Platform::Twitch, kappa(), T0 + 1000);
        assert!(combos(&run(&mut state, Platform::Twitch, pog(), T0 + 2000)).is_empty());
        assert!(combos(&run(&mut state, Platform::Twitch, kappa(), T0 + 3000)).is_empty());
        assert!(combos(&run(&mut state, Platform::Twitch, kappa(), T0 + 4000)).is_empty());
        // Más de 5 s desde la última repetición: empieza de nuevo.
        assert!(combos(&run(&mut state, Platform::Twitch, kappa(), T0 + 10_000)).is_empty());
        // Kick lleva su propia cuenta.
        assert!(combos(&run(&mut state, Platform::Kick, kappa(), T0 + 10_500)).is_empty());
    }

    #[test]
    fn several_repeats_in_one_message_count_each_time() {
        let mut state = state();
        let m = with_emotes(
            message("Ana", "", ChatRoles::default()),
            &["Kappa", "Kappa", "Kappa", "Kappa"],
        );
        assert_eq!(combos(&run(&mut state, Platform::Twitch, m, T0)), [3, 4]);
    }

    #[test]
    fn the_combo_command_tests_with_the_message_emote_or_the_last_one_seen() {
        let mut state = state();
        assert_eq!(
            command(&mut state, "!combo"),
            Reaction::default(),
            "sin emote conocido"
        );

        let with = with_emotes(message("Mod", "", mod_roles()), &["Kappa"]);
        let mut with = with;
        with.text = format!("!combo {}", with.text);
        for e in &mut with.emotes {
            e.start += 7;
            e.end += 7;
        }
        let r = run(&mut state, Platform::Twitch, with, T0);
        let [WidgetEvent::EmoteCombo(combo)] = r.events.as_slice() else {
            panic!("se esperaba un combo");
        };
        assert_eq!((combo.emote.name.as_str(), combo.count), ("Kappa", 3));

        // El último emote visto en el chat sirve para el siguiente `!combo`.
        let seen = with_emotes(message("Ana", "", ChatRoles::default()), &["Pog"]);
        run(&mut state, Platform::Kick, seen, T0);
        let r = command(&mut state, "!combo");
        let [WidgetEvent::EmoteCombo(combo)] = r.events.as_slice() else {
            panic!("se esperaba un combo");
        };
        assert_eq!(combo.emote.name, "Pog");
        assert_eq!(combo.emote.platform, Platform::Kick);
    }

    fn bursts(reaction: &Reaction) -> Vec<&EmoteBurst> {
        reaction
            .events
            .iter()
            .filter_map(|e| match e {
                WidgetEvent::EmoteBurst(b) => Some(b),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn an_explosion_needs_the_minimum_the_platform_and_200_ms_since_the_last() {
        let mut settings = settings();
        settings.overlay.emote_explosion.min_emotes = 2;
        settings.overlay.emote_explosion.platforms = vec![Platform::Twitch];
        settings.overlay.emote_explosion.particles = 30;
        let mut state = state_with(&settings);
        let two = || with_emotes(message("Ana", "", ChatRoles::default()), &["A", "B"]);
        let one = || with_emotes(message("Ana", "", ChatRoles::default()), &["A"]);

        assert!(bursts(&run(&mut state, Platform::Twitch, one(), T0)).is_empty());
        assert!(bursts(&run(&mut state, Platform::Kick, two(), T0)).is_empty());
        let r = run(&mut state, Platform::Twitch, two(), T0);
        let burst = bursts(&r);
        assert_eq!((burst[0].emotes.len(), burst[0].particles), (2, 30));
        assert!(bursts(&run(&mut state, Platform::Twitch, two(), T0 + 199)).is_empty());
        assert_eq!(
            bursts(&run(&mut state, Platform::Twitch, two(), T0 + 200)).len(),
            1
        );
    }

    #[test]
    fn a_burst_carries_at_most_twenty_emotes_and_commands_do_not_trigger_it() {
        let mut state = state();
        let names: Vec<String> = (0..30).map(|n| format!("E{n}")).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let m = with_emotes(message("Ana", "", ChatRoles::default()), &refs);
        let r = run(&mut state, Platform::Kick, m, T0);
        assert_eq!(bursts(&r)[0].emotes.len(), MAX_BURST_EMOTES);

        let mut cmd = with_emotes(message("Ana", "", ChatRoles::default()), &["Kappa"]);
        cmd.text = format!("!otra {}", cmd.text);
        let r = run(&mut state, Platform::Kick, cmd, T0 + 1000);
        assert!(r.events.is_empty());
    }

    #[test]
    fn combo_and_explosion_respect_their_widgets() {
        let mut settings = settings();
        settings.overlay.widgets.enabled = vec![Widget::Deaths];
        let mut state = state_with(&settings);
        let m = with_emotes(message("Ana", "", ChatRoles::default()), &["K", "K", "K"]);
        assert_eq!(run(&mut state, Platform::Kick, m, T0), Reaction::default());
    }

    fn poll() -> PollSnapshot {
        PollSnapshot {
            title: "¿Jugamos?".to_owned(),
            options: vec![
                PollOption {
                    label: "Sí".to_owned(),
                    votes: 3,
                },
                PollOption {
                    label: "No".to_owned(),
                    votes: 1,
                },
            ],
            duration_seconds: Some(60),
            remaining_seconds: Some(45),
        }
    }

    fn event(kind: EventKind) -> Event {
        Event {
            platform: Platform::Kick,
            received_at: Timestamp::from_unix_ms(T0),
            kind,
        }
    }

    #[test]
    fn poll_updates_become_absolute_states_and_the_end_clears_them() {
        let mut state = state();
        let r = state.handle(&event(EventKind::PollUpdated(poll())), T0);
        let [WidgetEvent::Poll(Some(poll))] = r.events.as_slice() else {
            panic!("se esperaba la encuesta");
        };
        assert_eq!(poll.title, "¿Jugamos?");
        assert_eq!(poll.ends_at_ms, Some(T0 + 45_000));
        assert!(!poll.finished);
        assert_eq!(poll.options[0].votes, 3);

        let r = state.handle(&event(EventKind::PollDeleted), T0);
        assert_eq!(r.events, [WidgetEvent::Poll(None)]);
    }

    #[test]
    fn a_poll_without_remaining_time_has_no_end_instant() {
        let mut state = state();
        let mut snapshot = poll();
        snapshot.remaining_seconds = None;
        let r = state.handle(&event(EventKind::PollUpdated(snapshot)), T0);
        let [WidgetEvent::Poll(Some(poll))] = r.events.as_slice() else {
            panic!("se esperaba la encuesta");
        };
        assert_eq!(poll.ends_at_ms, None);
    }

    #[test]
    fn the_pinned_message_appears_and_clears() {
        let mut state = state();
        let pinned = PinnedMessage {
            author: User::new("Mod"),
            text: "Reglas".to_owned(),
        };
        let r = state.handle(&event(EventKind::PinnedMessageUpdated(pinned.clone())), T0);
        assert_eq!(r.events, [WidgetEvent::Pinned(Some(pinned))]);
        let r = state.handle(&event(EventKind::PinnedMessageCleared), T0);
        assert_eq!(r.events, [WidgetEvent::Pinned(None)]);
    }

    #[test]
    fn disabled_poll_and_pinned_widgets_publish_nothing() {
        let mut settings = settings();
        settings.overlay.widgets.enabled = vec![Widget::Deaths];
        let mut state = state_with(&settings);
        for kind in [
            EventKind::PollUpdated(poll()),
            EventKind::PollDeleted,
            EventKind::PinnedMessageCleared,
            EventKind::StreamEnded,
        ] {
            assert_eq!(state.handle(&event(kind), T0), Reaction::default());
        }
    }

    // --- Servicio -------------------------------------------------------------------------------

    #[derive(Default)]
    struct Recorder {
        seen: Mutex<Vec<WidgetEvent>>,
    }

    impl OverlayPublisher for Recorder {
        fn publish(&self, event: OverlayEvent) -> Result<usize, OverlayError> {
            if let OverlayEvent::Widget(event) = event {
                self.seen.lock().unwrap().push(event);
            }
            Ok(1)
        }
    }

    impl Recorder {
        fn count(&self) -> usize {
            self.seen.lock().unwrap().len()
        }

        fn saw_visibility(&self, widget: Widget, visible: bool) -> bool {
            self.seen.lock().unwrap().iter().any(|event| {
                matches!(event, WidgetEvent::Visibility { widget: w, visible: v }
                    if *w == widget && *v == visible)
            })
        }
    }

    /// Almacén en memoria **solo de prueba** que cuenta los guardados.
    #[derive(Default)]
    struct MemoryStore {
        state: Mutex<WidgetPersistentState>,
        saves: Mutex<u32>,
        fail_load: bool,
    }

    impl WidgetStateStore for MemoryStore {
        fn load(&self) -> Result<WidgetPersistentState, WidgetStateError> {
            if self.fail_load {
                return Err(WidgetStateError::Store("ilegible".to_owned()));
            }
            Ok(self.state.lock().unwrap().clone())
        }

        fn save(&self, state: &WidgetPersistentState) -> Result<(), WidgetStateError> {
            *self.state.lock().unwrap() = state.clone();
            *self.saves.lock().unwrap() += 1;
            Ok(())
        }
    }

    struct FakeSender {
        sent: Arc<Mutex<Vec<String>>>,
    }

    impl ChatSender for FakeSender {
        fn platform(&self) -> Platform {
            Platform::Kick
        }

        fn send<'a>(&'a self, text: &'a ChatText) -> SendFuture<'a> {
            self.sent.lock().unwrap().push(text.as_str().to_owned());
            Box::pin(async { Ok(SentMessage { id: None }) })
        }
    }

    fn wait_until(mut condition: impl FnMut() -> bool, what: &str) {
        for _ in 0..300 {
            if condition() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no ocurrió a tiempo: {what}");
    }

    struct Harness {
        _runtime: Runtime,
        bus: EventBus,
        recorder: Arc<Recorder>,
        store: Arc<MemoryStore>,
        sent: Arc<Mutex<Vec<String>>>,
        live: watch::Sender<WidgetLive>,
        _service: WidgetService,
    }

    fn harness(store: MemoryStore) -> Harness {
        let runtime = Runtime::new().unwrap();
        let bus = EventBus::new();
        let recorder = Arc::new(Recorder::default());
        let store = Arc::new(store);
        let sent = Arc::new(Mutex::new(Vec::new()));
        let registry = SenderRegistry::default();
        registry.add_sender(Arc::new(FakeSender { sent: sent.clone() }));
        let live = watch::channel(live_settings(&settings())).0;
        let service = WidgetService::start(
            runtime.handle(),
            &bus,
            recorder.clone(),
            store.clone(),
            ChatHandle::new(registry, runtime.handle().clone()),
            &settings(),
            WidgetChannels {
                rules: watch::channel(ChatSettings::default()).1,
                live: live.subscribe(),
            },
        );
        Harness {
            _runtime: runtime,
            bus,
            recorder,
            store,
            sent,
            live,
            _service: service,
        }
    }

    fn live_settings(settings: &Settings) -> WidgetLive {
        (
            settings.overlay.widgets.clone(),
            settings.overlay.emote_explosion.clone(),
        )
    }

    #[test]
    fn reconfigure_reports_the_visibility_of_every_widget() {
        let mut state = state();
        let mut live = live_settings(&settings());
        live.0.enabled = vec![Widget::Poll];
        let events = state.reconfigure(live);
        assert_eq!(events.len(), Widget::ALL.len());
        for event in events {
            let WidgetEvent::Visibility { widget, visible } = event else {
                panic!("solo debe informar de la visibilidad");
            };
            assert_eq!(visible, widget == Widget::Poll, "{widget:?}");
        }
    }

    #[test]
    fn saved_widget_settings_reach_the_running_service() {
        let h = harness(MemoryStore::default());
        let mut live = live_settings(&settings());
        live.0.enabled = vec![Widget::Poll];
        h.live.send_replace(live);
        wait_until(
            || h.recorder.saw_visibility(Widget::Stopwatch, false),
            "el widget desactivado deja de verse",
        );
        assert!(h.recorder.saw_visibility(Widget::Poll, true));
    }

    fn live_command(text: &str) -> Event {
        Event {
            platform: Platform::Kick,
            received_at: Timestamp::from(SystemTime::now()),
            kind: EventKind::Chat(message("Mod", text, mod_roles())),
        }
    }

    #[test]
    fn the_service_publishes_initial_states_answers_in_chat_and_saves() {
        use syon_app::EventSink;
        let h = harness(MemoryStore {
            state: Mutex::new(WidgetPersistentState {
                deaths: 7,
                ..WidgetPersistentState::default()
            }),
            ..MemoryStore::default()
        });
        assert!(
            h.recorder
                .seen
                .lock()
                .unwrap()
                .contains(&WidgetEvent::DeathCounter(DeathCounter { count: 7 })),
            "el estado guardado se publica al arrancar"
        );
        let before = h.recorder.count();

        h.bus.publish(live_command("!death +"));
        wait_until(
            || !h.sent.lock().unwrap().is_empty(),
            "la respuesta en el chat",
        );
        assert_eq!(h.sent.lock().unwrap()[0], "Muertes: 8");
        wait_until(|| *h.store.saves.lock().unwrap() == 1, "el guardado");
        assert_eq!(h.store.state.lock().unwrap().deaths, 8);
        assert_eq!(h.recorder.count(), before + 1);
    }

    #[test]
    fn an_unreadable_store_starts_blank_and_never_saves() {
        use syon_app::EventSink;
        let h = harness(MemoryStore {
            fail_load: true,
            ..MemoryStore::default()
        });
        h.bus.publish(live_command("!death +"));
        wait_until(|| !h.sent.lock().unwrap().is_empty(), "la respuesta");
        // La cuenta sigue funcionando en pantalla, pero no se escribe sobre lo que no se pudo leer.
        assert_eq!(h.sent.lock().unwrap()[0], "Muertes: 1");
        std::thread::sleep(Duration::from_millis(1300));
        assert_eq!(*h.store.saves.lock().unwrap(), 0);
    }

    #[test]
    fn counted_chatters_are_published_and_saved_on_the_next_tick() {
        use syon_app::EventSink;
        let h = harness(MemoryStore::default());
        let before = h.recorder.count();
        h.bus.publish(Event {
            platform: Platform::Kick,
            received_at: Timestamp::from(SystemTime::now()),
            kind: EventKind::Chat(message("Ana", "hola", ChatRoles::default())),
        });
        wait_until(
            || *h.store.saves.lock().unwrap() >= 1,
            "el guardado de chatters",
        );
        assert!(h.recorder.count() > before);
        let saved = h.store.state.lock().unwrap().clone();
        assert_eq!(saved.chatter_days[0].entries[0].name, "Ana");
    }

    #[test]
    fn dropping_the_service_unsubscribes_it_from_the_bus() {
        use syon_app::EventSink;
        let h = harness(MemoryStore::default());
        assert!(h.bus.stats().iter().any(|s| s.name == "widgets"));
        let Harness {
            bus,
            _service,
            _runtime,
            ..
        } = h;
        drop(_service);
        std::thread::sleep(Duration::from_millis(50));
        bus.publish(live_command("!death +"));
        assert!(!bus.stats().iter().any(|s| s.name == "widgets"));
        drop(_runtime);
    }

    #[test]
    fn el_shoutout_admite_la_plataforma_antes_del_nombre() {
        let origin = Platform::Kick;
        assert_eq!(
            shoutout_target(origin, "twitch abc"),
            (Platform::Twitch, Some("abc"))
        );
        assert_eq!(shoutout_target(origin, "abc"), (origin, Some("abc")));
        assert_eq!(shoutout_target(origin, "twitch"), (origin, Some("twitch")));
        assert_eq!(spoken_duration_ms("5 min"), parse_duration_ms("5m"));
    }
}
