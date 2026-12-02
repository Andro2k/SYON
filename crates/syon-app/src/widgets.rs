use std::{error::Error, fmt};
use syon_domain::{ChatEmote, ChatRoles, PinnedMessage, Platform, PollOption, PollSnapshot};

/// Los once widgets del overlay (diseño 009). Cada uno se puede ocultar por separado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Widget {
    /// Mención a otro canal con su avatar y enlace.
    Shoutout,
    /// Repetición del mismo emote.
    EmoteCombo,
    /// Encuesta en vivo.
    Poll,
    /// Contador de muertes.
    Deaths,
    /// Marcador de victorias y derrotas.
    Score,
    /// Mensaje fijado.
    Pinned,
    /// Top diario de chatters.
    Chatters,
    /// Reloj local.
    Clock,
    /// Temporizador (cuenta atrás).
    Timer,
    /// Cronómetro.
    Stopwatch,
    /// Explosión de emotes.
    EmoteExplosion,
}

impl Widget {
    /// Los once widgets, en el orden de las rutas del diseño.
    pub const ALL: [Widget; 11] = [
        Widget::Shoutout,
        Widget::EmoteCombo,
        Widget::Poll,
        Widget::Deaths,
        Widget::Score,
        Widget::Pinned,
        Widget::Chatters,
        Widget::Clock,
        Widget::Timer,
        Widget::Stopwatch,
        Widget::EmoteExplosion,
    ];

    /// Nombre de su ruta, `/widgets/<slug>`.
    pub fn slug(self) -> &'static str {
        match self {
            Self::Shoutout => "shoutout",
            Self::EmoteCombo => "emote-combo",
            Self::Poll => "poll",
            Self::Deaths => "deaths",
            Self::Score => "score",
            Self::Pinned => "pinned",
            Self::Chatters => "chatters",
            Self::Clock => "clock",
            Self::Timer => "timer",
            Self::Stopwatch => "stopwatch",
            Self::EmoteExplosion => "emote-explosion",
        }
    }
}

/// Un emote con la plataforma que lo sirve, listo para armar la URL de su imagen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmoteRef {
    /// Plataforma del emote.
    pub platform: Platform,
    /// Identificador del emote en la plataforma.
    pub id: String,
    /// Nombre que se muestra.
    pub name: String,
}

/// Mención a otro canal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shoutout {
    /// Nombre del canal mencionado.
    pub channel: String,
    /// Dirección de su avatar, si se pudo obtener.
    pub avatar: Option<String>,
    /// Enlace a su canal.
    pub link: String,
}

/// Repetición del mismo emote que supera el mínimo del combo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmoteCombo {
    /// Emote repetido.
    pub emote: EmoteRef,
    /// Veces que se repitió dentro del intervalo.
    pub count: u32,
}

/// Emotes que salen disparados en la explosión.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmoteBurst {
    /// Emotes del mensaje que la provocó.
    pub emotes: Vec<EmoteRef>,
    /// Cantidad de partículas que dibuja la página.
    pub particles: u32,
}

/// Encuesta lista para dibujar: los porcentajes y el tiempo restante los calcula la página.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PollState {
    /// Pregunta.
    pub title: String,
    /// Opciones con sus votos.
    pub options: Vec<PollOption>,
    /// Instante absoluto en que termina (milisegundos desde la época Unix), si se conoce.
    pub ends_at_ms: Option<i64>,
    /// `true` cuando la votación terminó y se muestran los resultados.
    pub finished: bool,
}

impl PollState {
    /// Convierte lo que informa la plataforma en un estado con instante absoluto de fin.
    ///
    /// Si la plataforma no dice cuánto queda, o la suma desborda, no hay instante de fin: no se inventa.
    pub fn from_snapshot(snapshot: &PollSnapshot, now_ms: i64) -> Self {
        let ends_at_ms = snapshot
            .remaining_seconds
            .and_then(|seconds| i64::from(seconds).checked_mul(1000))
            .and_then(|remaining| now_ms.checked_add(remaining));
        Self {
            title: snapshot.title.clone(),
            options: snapshot.options.clone(),
            ends_at_ms,
            finished: false,
        }
    }
}

/// Contador de muertes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DeathCounter {
    /// Muertes acumuladas.
    pub count: u64,
}

/// Marcador de victorias y derrotas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Score {
    /// Victorias.
    pub wins: u64,
    /// Derrotas.
    pub losses: u64,
}

/// Mensajes que escribió una persona en un día.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatterCount {
    /// Nombre que se muestra.
    pub name: String,
    /// Mensajes válidos del día.
    pub count: u64,
    /// Color del nombre, si la plataforma lo indicó.
    pub color: Option<String>,
    /// Roles conocidos, que la página muestra como etiquetas de texto.
    pub roles: ChatRoles,
}

/// Clasificación del día que muestra el widget.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TopChatters {
    /// Los primeros del día, de más a menos mensajes.
    pub entries: Vec<ChatterCount>,
    /// Mensajes válidos de todos los chatters del día.
    pub total: u64,
}

/// Mensajes por persona en un día UTC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatterDay {
    /// Día UTC como días desde la época Unix.
    pub utc_day: i64,
    /// Una entrada por persona.
    pub entries: Vec<ChatterCount>,
}

/// Lo que sobrevive a un reinicio: contadores y chatters diarios.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WidgetPersistentState {
    /// Muertes acumuladas.
    pub deaths: u64,
    /// Marcador.
    pub score: Score,
    /// Chatters de cada día conservado.
    pub chatter_days: Vec<ChatterDay>,
}

/// No se pudo leer o guardar el estado duradero de los widgets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WidgetStateError {
    /// Fallo del almacén, sin rutas ni datos privados.
    Store(String),
}

impl fmt::Display for WidgetStateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Store(detail) => {
                write!(f, "no se pudo acceder al estado de los widgets: {detail}")
            }
        }
    }
}

impl Error for WidgetStateError {}

/// Puerto de almacenamiento del estado duradero de los widgets. Un fallo se devuelve siempre: no hay
/// copia en memoria que haga pasar por guardado lo que no lo está.
pub trait WidgetStateStore: Send + Sync {
    /// Lee el estado guardado; uno vacío si no hay nada.
    fn load(&self) -> Result<WidgetPersistentState, WidgetStateError>;

    /// Guarda el estado completo de forma atómica.
    fn save(&self, state: &WidgetPersistentState) -> Result<(), WidgetStateError>;
}

/// Fase de un temporizador o un cronómetro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockPhase {
    /// Sin empezar o ya detenido.
    Idle,
    /// Contando.
    Running,
    /// En pausa.
    Paused,
    /// La cuenta atrás llegó a cero.
    Finished,
}

/// Estado de un temporizador o un cronómetro con instantes absolutos (milisegundos desde la época Unix),
/// de modo que la página calcula el tiempo con su reloj y nadie tiene que corregirlo al reenviarlo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockState {
    /// Fase actual.
    pub phase: ClockPhase,
    /// Duración total de la cuenta atrás; cero en un cronómetro.
    pub duration_ms: u64,
    /// Instante de inicio mientras corre. En un cronómetro es el inicio «virtual» que descuenta lo ya
    /// acumulado.
    pub started_at_ms: Option<i64>,
    /// Instante en que la cuenta atrás llega a cero mientras corre; `None` en un cronómetro.
    pub ends_at_ms: Option<i64>,
    /// Con la cuenta parada: lo que queda (cuenta atrás) o lo acumulado (cronómetro).
    pub frozen_ms: u64,
}

impl ClockState {
    const IDLE: Self = Self {
        phase: ClockPhase::Idle,
        duration_ms: 0,
        started_at_ms: None,
        ends_at_ms: None,
        frozen_ms: 0,
    };
}

/// Una orden de reloj que no se puede cumplir en el estado actual.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockError {
    /// La duración pedida es cero.
    ZeroDuration,
    /// El instante calculado no cabe en un entero de 64 bits.
    Overflow,
    /// Había que pausar algo que no está corriendo.
    NotRunning,
    /// Había que reanudar algo que no está en pausa.
    NotPaused,
    /// El cronómetro ya empezó.
    AlreadyStarted,
}

impl fmt::Display for ClockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::ZeroDuration => "la duración debe ser mayor que cero",
            Self::Overflow => "la duración es demasiado grande",
            Self::NotRunning => "no está corriendo",
            Self::NotPaused => "no está en pausa",
            Self::AlreadyStarted => "ya empezó",
        })
    }
}

impl Error for ClockError {}

/// Temporizador: cuenta atrás cuyos instantes se dan de fuera, sin reloj propio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Countdown {
    state: ClockState,
}

impl Countdown {
    /// Un temporizador detenido.
    pub fn new() -> Self {
        Self {
            state: ClockState::IDLE,
        }
    }

    /// Empieza una cuenta atrás de `duration_ms`, descartando la anterior.
    pub fn start(&mut self, duration_ms: u64, now_ms: i64) -> Result<(), ClockError> {
        if duration_ms == 0 {
            return Err(ClockError::ZeroDuration);
        }
        let ends_at = add_ms(now_ms, duration_ms)?;
        self.state = ClockState {
            phase: ClockPhase::Running,
            duration_ms,
            started_at_ms: Some(now_ms),
            ends_at_ms: Some(ends_at),
            frozen_ms: 0,
        };
        Ok(())
    }

    /// Pausa la cuenta. Si ya llegó a cero, queda terminada en vez de en pausa.
    pub fn pause(&mut self, now_ms: i64) -> Result<(), ClockError> {
        let current = self.snapshot(now_ms);
        match current.phase {
            ClockPhase::Running => {
                let remaining = current
                    .ends_at_ms
                    .map_or(0, |end| remaining_ms(end, now_ms));
                self.state = ClockState {
                    phase: ClockPhase::Paused,
                    started_at_ms: None,
                    ends_at_ms: None,
                    frozen_ms: remaining,
                    ..current
                };
                Ok(())
            }
            ClockPhase::Finished => {
                self.state = current;
                Ok(())
            }
            ClockPhase::Idle | ClockPhase::Paused => Err(ClockError::NotRunning),
        }
    }

    /// Reanuda una cuenta en pausa con lo que le quedaba.
    pub fn resume(&mut self, now_ms: i64) -> Result<(), ClockError> {
        if self.state.phase != ClockPhase::Paused {
            return Err(ClockError::NotPaused);
        }
        let ends_at = add_ms(now_ms, self.state.frozen_ms)?;
        self.state = ClockState {
            phase: ClockPhase::Running,
            started_at_ms: Some(now_ms),
            ends_at_ms: Some(ends_at),
            frozen_ms: 0,
            ..self.state
        };
        Ok(())
    }

    /// Detiene la cuenta y la deja vacía. Repetirlo no cambia nada.
    pub fn stop(&mut self) {
        self.state = ClockState::IDLE;
    }

    /// Estado en el instante dado: una cuenta que ya pasó de su fin se ve como terminada.
    pub fn snapshot(&self, now_ms: i64) -> ClockState {
        match (self.state.phase, self.state.ends_at_ms) {
            (ClockPhase::Running, Some(end)) if now_ms >= end => ClockState {
                phase: ClockPhase::Finished,
                started_at_ms: None,
                ends_at_ms: None,
                frozen_ms: 0,
                ..self.state
            },
            _ => self.state,
        }
    }
}

impl Default for Countdown {
    fn default() -> Self {
        Self::new()
    }
}

/// Cronómetro: cuenta hacia arriba con instantes dados de fuera.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stopwatch {
    state: ClockState,
}

impl Stopwatch {
    /// Un cronómetro en cero.
    pub fn new() -> Self {
        Self {
            state: ClockState::IDLE,
        }
    }

    /// Empieza desde cero. Si ya empezó, hay que reiniciarlo antes.
    pub fn start(&mut self, now_ms: i64) -> Result<(), ClockError> {
        if self.state.phase != ClockPhase::Idle {
            return Err(ClockError::AlreadyStarted);
        }
        self.state = ClockState {
            phase: ClockPhase::Running,
            started_at_ms: Some(now_ms),
            ..ClockState::IDLE
        };
        Ok(())
    }

    /// Pausa conservando lo acumulado.
    pub fn pause(&mut self, now_ms: i64) -> Result<(), ClockError> {
        let (ClockPhase::Running, Some(start)) = (self.state.phase, self.state.started_at_ms)
        else {
            return Err(ClockError::NotRunning);
        };
        self.state = ClockState {
            phase: ClockPhase::Paused,
            started_at_ms: None,
            frozen_ms: elapsed_ms(start, now_ms),
            ..self.state
        };
        Ok(())
    }

    /// Reanuda desde lo acumulado.
    pub fn resume(&mut self, now_ms: i64) -> Result<(), ClockError> {
        if self.state.phase != ClockPhase::Paused {
            return Err(ClockError::NotPaused);
        }
        let frozen = i64::try_from(self.state.frozen_ms).map_err(|_| ClockError::Overflow)?;
        let started = now_ms.checked_sub(frozen).ok_or(ClockError::Overflow)?;
        self.state = ClockState {
            phase: ClockPhase::Running,
            started_at_ms: Some(started),
            frozen_ms: 0,
            ..self.state
        };
        Ok(())
    }

    /// Vuelve a cero. Repetirlo no cambia nada.
    pub fn reset(&mut self) {
        self.state = ClockState::IDLE;
    }

    /// Estado actual. No depende del instante: el cronómetro no termina solo.
    pub fn snapshot(&self) -> ClockState {
        self.state
    }
}

impl Default for Stopwatch {
    fn default() -> Self {
        Self::new()
    }
}

/// Un instante más una duración, sin desbordar.
fn add_ms(now_ms: i64, duration_ms: u64) -> Result<i64, ClockError> {
    i64::try_from(duration_ms)
        .ok()
        .and_then(|duration| now_ms.checked_add(duration))
        .ok_or(ClockError::Overflow)
}

/// Milisegundos que faltan hasta `end_ms`, sin bajar de cero.
fn remaining_ms(end_ms: i64, now_ms: i64) -> u64 {
    u64::try_from(end_ms.saturating_sub(now_ms)).unwrap_or(0)
}

/// Milisegundos desde `start_ms`, sin bajar de cero si el reloj retrocedió.
fn elapsed_ms(start_ms: i64, now_ms: i64) -> u64 {
    u64::try_from(now_ms.saturating_sub(start_ms)).unwrap_or(0)
}

/// Lo que viaja a las páginas de los widgets: estados completos, no diferencias.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WidgetEvent {
    /// Mención a otro canal.
    Shoutout(Shoutout),
    /// Combo de un emote.
    EmoteCombo(EmoteCombo),
    /// Encuesta actual; `None` cuando no hay ninguna.
    Poll(Option<PollState>),
    /// Contador de muertes.
    DeathCounter(DeathCounter),
    /// Marcador.
    Score(Score),
    /// Mensaje fijado; `None` cuando se retiró.
    Pinned(Option<PinnedMessage>),
    /// Top de chatters del día.
    Chatters(TopChatters),
    /// Temporizador.
    Timer(ClockState),
    /// Cronómetro.
    Stopwatch(ClockState),
    /// Explosión de emotes.
    EmoteBurst(EmoteBurst),
    /// Mostrar u ocultar un widget; ocultarlo conserva su estado.
    Visibility {
        /// Widget afectado.
        widget: Widget,
        /// `true` para mostrarlo.
        visible: bool,
    },
}

impl EmoteRef {
    /// Referencia a un emote de un mensaje de chat de la plataforma dada.
    pub fn from_chat(platform: Platform, emote: &ChatEmote) -> Self {
        Self {
            platform,
            id: emote.id.clone(),
            name: emote.text.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use syon_domain::User;

    const T0: i64 = 1_700_000_000_000;

    #[test]
    fn the_eleven_widgets_have_distinct_slugs() {
        let mut slugs: Vec<&str> = Widget::ALL.iter().map(|w| w.slug()).collect();
        slugs.sort_unstable();
        slugs.dedup();
        assert_eq!(slugs.len(), 11);
        assert!(slugs.contains(&"emote-explosion"));
    }

    #[test]
    fn widget_events_and_snapshots_compare_by_value() {
        let score = WidgetEvent::Score(Score { wins: 2, losses: 1 });
        assert_eq!(score, WidgetEvent::Score(Score { wins: 2, losses: 1 }));
        assert_ne!(score, WidgetEvent::Score(Score { wins: 2, losses: 2 }));
        assert_ne!(
            WidgetEvent::Visibility {
                widget: Widget::Clock,
                visible: true
            },
            WidgetEvent::Visibility {
                widget: Widget::Clock,
                visible: false
            }
        );
    }

    #[test]
    fn an_empty_poll_or_pin_snapshot_is_distinct_from_a_present_one() {
        let pinned = PinnedMessage {
            author: User::new("ana"),
            text: "hola".to_owned(),
        };
        assert_ne!(WidgetEvent::Pinned(None), WidgetEvent::Pinned(Some(pinned)));
        assert_eq!(WidgetEvent::Poll(None), WidgetEvent::Poll(None));
        let poll = PollState {
            title: "¿Sí?".to_owned(),
            options: Vec::new(),
            ends_at_ms: None,
            finished: false,
        };
        assert_ne!(WidgetEvent::Poll(None), WidgetEvent::Poll(Some(poll)));
    }

    #[test]
    fn poll_state_gets_an_absolute_end_only_when_the_platform_gives_the_remaining_time() {
        let snapshot = PollSnapshot {
            title: "t".to_owned(),
            options: vec![PollOption {
                label: "a".to_owned(),
                votes: 2,
            }],
            duration_seconds: Some(30),
            remaining_seconds: Some(12),
        };
        let state = PollState::from_snapshot(&snapshot, T0);
        assert_eq!(state.ends_at_ms, Some(T0 + 12_000));
        assert_eq!(state.options[0].votes, 2);

        let unknown = PollSnapshot {
            remaining_seconds: None,
            ..snapshot.clone()
        };
        assert_eq!(PollState::from_snapshot(&unknown, T0).ends_at_ms, None);
        // Un instante cercano al máximo no desborda: simplemente no hay fin.
        assert_eq!(
            PollState::from_snapshot(&snapshot, i64::MAX).ends_at_ms,
            None
        );
    }

    #[test]
    fn countdown_start_pause_resume_and_stop() {
        let mut countdown = Countdown::new();
        assert_eq!(countdown.snapshot(T0).phase, ClockPhase::Idle);

        countdown.start(60_000, T0).unwrap();
        let running = countdown.snapshot(T0 + 10_000);
        assert_eq!(running.phase, ClockPhase::Running);
        assert_eq!(running.started_at_ms, Some(T0));
        assert_eq!(running.ends_at_ms, Some(T0 + 60_000));

        countdown.pause(T0 + 20_000).unwrap();
        let paused = countdown.snapshot(T0 + 99_000);
        assert_eq!(paused.phase, ClockPhase::Paused);
        assert_eq!(paused.frozen_ms, 40_000);
        assert_eq!(paused.ends_at_ms, None);

        countdown.resume(T0 + 100_000).unwrap();
        assert_eq!(
            countdown.snapshot(T0 + 100_000).ends_at_ms,
            Some(T0 + 140_000)
        );

        countdown.stop();
        assert_eq!(countdown.snapshot(T0 + 100_000).phase, ClockPhase::Idle);
    }

    #[test]
    fn countdown_finishes_by_itself_and_stays_finished() {
        let mut countdown = Countdown::new();
        countdown.start(5_000, T0).unwrap();
        assert_eq!(countdown.snapshot(T0 + 4_999).phase, ClockPhase::Running);
        assert_eq!(countdown.snapshot(T0 + 5_000).phase, ClockPhase::Finished);
        // Pausar una cuenta que ya terminó la deja terminada, sin error.
        countdown.pause(T0 + 9_000).unwrap();
        assert_eq!(countdown.snapshot(T0 + 9_000).phase, ClockPhase::Finished);
        assert_eq!(countdown.snapshot(T0 + 9_000).frozen_ms, 0);
    }

    #[test]
    fn countdown_edge_cases_zero_duration_repeated_orders_and_overflow() {
        let mut countdown = Countdown::new();
        assert_eq!(countdown.start(0, T0), Err(ClockError::ZeroDuration));
        assert_eq!(countdown.snapshot(T0).phase, ClockPhase::Idle);
        assert_eq!(countdown.pause(T0), Err(ClockError::NotRunning));
        assert_eq!(countdown.resume(T0), Err(ClockError::NotPaused));

        countdown.start(1_000, T0).unwrap();
        countdown.pause(T0 + 100).unwrap();
        // Pausar dos veces es un error y no cambia lo que quedaba.
        assert_eq!(countdown.pause(T0 + 500), Err(ClockError::NotRunning));
        assert_eq!(countdown.snapshot(T0 + 500).frozen_ms, 900);
        // Detener dos veces es inocuo.
        countdown.stop();
        countdown.stop();
        assert_eq!(countdown.snapshot(T0).phase, ClockPhase::Idle);

        assert_eq!(countdown.start(10, i64::MAX), Err(ClockError::Overflow));
        assert_eq!(countdown.start(u64::MAX, 0), Err(ClockError::Overflow));
    }

    #[test]
    fn stopwatch_start_pause_resume_and_reset() {
        let mut stopwatch = Stopwatch::new();
        assert_eq!(stopwatch.snapshot().phase, ClockPhase::Idle);

        stopwatch.start(T0).unwrap();
        assert_eq!(stopwatch.snapshot().started_at_ms, Some(T0));
        assert_eq!(stopwatch.start(T0 + 1), Err(ClockError::AlreadyStarted));

        stopwatch.pause(T0 + 7_000).unwrap();
        assert_eq!(stopwatch.snapshot().phase, ClockPhase::Paused);
        assert_eq!(stopwatch.snapshot().frozen_ms, 7_000);
        assert_eq!(stopwatch.pause(T0 + 8_000), Err(ClockError::NotRunning));

        // Al reanudar, el inicio virtual descuenta lo ya acumulado.
        stopwatch.resume(T0 + 20_000).unwrap();
        assert_eq!(stopwatch.snapshot().started_at_ms, Some(T0 + 13_000));
        assert_eq!(stopwatch.resume(T0 + 21_000), Err(ClockError::NotPaused));

        stopwatch.reset();
        stopwatch.reset();
        assert_eq!(stopwatch.snapshot().phase, ClockPhase::Idle);
        assert_eq!(stopwatch.snapshot().frozen_ms, 0);
    }

    #[test]
    fn stopwatch_survives_a_clock_that_goes_backwards_and_overflow() {
        let mut stopwatch = Stopwatch::new();
        stopwatch.start(T0).unwrap();
        stopwatch.pause(T0 - 5_000).unwrap();
        assert_eq!(stopwatch.snapshot().frozen_ms, 0);

        let mut near_min = Stopwatch::new();
        near_min.start(0).unwrap();
        near_min.pause(100).unwrap();
        assert_eq!(near_min.resume(i64::MIN), Err(ClockError::Overflow));
    }

    #[test]
    fn emote_ref_is_built_from_a_chat_emote() {
        let emote = ChatEmote {
            id: "25".to_owned(),
            text: "Kappa".to_owned(),
            start: 0,
            end: 5,
        };
        assert_eq!(
            EmoteRef::from_chat(Platform::Twitch, &emote),
            EmoteRef {
                platform: Platform::Twitch,
                id: "25".to_owned(),
                name: "Kappa".to_owned()
            }
        );
    }
}
