//! Mensajes periódicos o temporizadores de chat ([diseño 031](../../../docs/designs/031-mensajes-periodicos.md)).
//!
//! Aquí solo hay datos y reglas puras: qué es un temporizador, cuándo es válido y cuándo le toca
//! enviar. Despertarlo, contar las líneas del chat y enviar el mensaje es trabajo del engine. El
//! tiempo entra como parámetro (`Instant`), así que las pruebas fabrican los instantes sin reloj
//! falso.

use crate::{ChatText, MAX_CHAT_LENGTH, SendError};
use std::{
    collections::HashSet,
    error::Error,
    fmt,
    time::{Duration, Instant},
};
use syon_domain::Platform;

/// Temporizadores que se pueden guardar a la vez.
pub const MAX_TIMERS: usize = 10;
/// Mensajes que rotan dentro de un temporizador.
pub const MAX_TIMER_MESSAGES: usize = 5;
/// Intervalo mínimo entre dos envíos, en minutos: un intervalo corto parece spam.
pub const MIN_TIMER_INTERVAL_MINUTES: u32 = 1;
/// Intervalo máximo entre dos envíos, en minutos (un día).
pub const MAX_TIMER_INTERVAL_MINUTES: u32 = 1_440;
/// Líneas de chat mínimas que se pueden exigir entre dos envíos.
pub const MAX_TIMER_LINES: u32 = 1_000;
/// Longitud máxima del nombre de un temporizador, contada en caracteres.
pub const MAX_TIMER_NAME_CHARS: usize = 40;
/// Espera tras un envío que no salió por ninguna plataforma, antes de volver a intentarlo.
pub const TIMER_RETRY_AFTER: Duration = Duration::from_secs(30);

/// Mensaje que SYON manda al chat cada cierto tiempo, en las plataformas elegidas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatTimer {
    /// Nombre, único sin distinguir mayúsculas.
    pub name: String,
    /// De 1 a [`MAX_TIMER_MESSAGES`] textos literales; con varios, sale uno por envío y en orden.
    pub messages: Vec<String>,
    /// Minutos entre dos envíos.
    pub interval_minutes: u32,
    /// Líneas de chat que deben llegar desde el último envío; 0 no exige ninguna.
    pub min_lines: u32,
    /// Plataformas donde envía; nunca vacío.
    pub platforms: Vec<Platform>,
    /// Si el temporizador envía.
    pub enabled: bool,
}

impl ChatTimer {
    /// Temporizador nuevo y sin mensajes, con los valores por defecto de la pantalla: cada 15 minutos,
    /// sin exigir líneas, en las dos plataformas y activo. Le faltan los mensajes para ser válido.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            messages: Vec::new(),
            interval_minutes: 15,
            min_lines: 0,
            platforms: vec![Platform::Kick, Platform::Twitch],
            enabled: true,
        }
    }

    /// Tiempo entre dos envíos.
    pub fn interval(&self) -> Duration {
        Duration::from_secs(u64::from(self.interval_minutes) * 60)
    }

    /// Comprueba este temporizador por sí solo; la unicidad del nombre y el máximo de temporizadores
    /// los comprueba [`validate_timers`].
    pub fn validate(&self) -> Result<(), TimerError> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err(TimerError::NameEmpty);
        }
        if name.chars().count() > MAX_TIMER_NAME_CHARS {
            return Err(TimerError::NameTooLong {
                max: MAX_TIMER_NAME_CHARS,
            });
        }
        if self.messages.is_empty() {
            return Err(TimerError::NoMessages);
        }
        if self.messages.len() > MAX_TIMER_MESSAGES {
            return Err(TimerError::TooManyMessages {
                max: MAX_TIMER_MESSAGES,
            });
        }
        for (index, message) in self.messages.iter().enumerate() {
            match ChatText::new(message) {
                Ok(_) => {}
                Err(SendError::TooLong { .. }) => {
                    return Err(TimerError::MessageTooLong {
                        number: index + 1,
                        max: MAX_CHAT_LENGTH,
                    });
                }
                Err(_) => return Err(TimerError::MessageEmpty { number: index + 1 }),
            }
        }
        if !(MIN_TIMER_INTERVAL_MINUTES..=MAX_TIMER_INTERVAL_MINUTES)
            .contains(&self.interval_minutes)
        {
            return Err(TimerError::Interval {
                min: MIN_TIMER_INTERVAL_MINUTES,
                max: MAX_TIMER_INTERVAL_MINUTES,
            });
        }
        if self.min_lines > MAX_TIMER_LINES {
            return Err(TimerError::Lines {
                max: MAX_TIMER_LINES,
            });
        }
        if self.platforms.is_empty() {
            return Err(TimerError::NoPlatforms);
        }
        Ok(())
    }
}

/// Comprueba la lista completa: el máximo de temporizadores, cada uno y que no repitan nombre.
///
/// El error lleva el nombre del temporizador que falló, para que quien lo muestre diga cuál es.
pub fn validate_timers(timers: &[ChatTimer]) -> Result<(), (String, TimerError)> {
    if timers.len() > MAX_TIMERS {
        return Err((String::new(), TimerError::TooManyTimers { max: MAX_TIMERS }));
    }
    let mut seen = HashSet::new();
    for timer in timers {
        timer
            .validate()
            .map_err(|error| (timer.name.clone(), error))?;
        if !seen.insert(timer.name.trim().to_lowercase()) {
            return Err((timer.name.clone(), TimerError::DuplicateName));
        }
    }
    Ok(())
}

/// Motivo por el que un temporizador o la lista de temporizadores no es válida.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimerError {
    /// El nombre está vacío.
    NameEmpty,
    /// El nombre supera el máximo de caracteres.
    NameTooLong {
        /// Máximo de caracteres admitido.
        max: usize,
    },
    /// Otro temporizador tiene el mismo nombre.
    DuplicateName,
    /// No tiene ningún mensaje.
    NoMessages,
    /// Tiene más mensajes de los permitidos.
    TooManyMessages {
        /// Máximo de mensajes admitido.
        max: usize,
    },
    /// Un mensaje queda vacío al recortar los espacios.
    MessageEmpty {
        /// Posición del mensaje, desde 1.
        number: usize,
    },
    /// Un mensaje supera el máximo de caracteres del chat.
    MessageTooLong {
        /// Posición del mensaje, desde 1.
        number: usize,
        /// Máximo de caracteres admitido.
        max: usize,
    },
    /// El intervalo está fuera del rango permitido.
    Interval {
        /// Mínimo de minutos.
        min: u32,
        /// Máximo de minutos.
        max: u32,
    },
    /// Las líneas de chat exigidas superan el máximo.
    Lines {
        /// Máximo de líneas admitido.
        max: u32,
    },
    /// No hay ninguna plataforma elegida.
    NoPlatforms,
    /// Hay más temporizadores de los permitidos.
    TooManyTimers {
        /// Máximo de temporizadores admitido.
        max: usize,
    },
}

impl fmt::Display for TimerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NameEmpty => f.write_str("el nombre está vacío"),
            Self::NameTooLong { max } => {
                write!(f, "el nombre supera el máximo de {max} caracteres")
            }
            Self::DuplicateName => f.write_str("ya hay otro temporizador con ese nombre"),
            Self::NoMessages => f.write_str("necesita al menos un mensaje"),
            Self::TooManyMessages { max } => write!(f, "admite como máximo {max} mensajes"),
            Self::MessageEmpty { number } => write!(f, "el mensaje {number} está vacío"),
            Self::MessageTooLong { number, max } => {
                write!(
                    f,
                    "el mensaje {number} supera el máximo de {max} caracteres"
                )
            }
            Self::Interval { min, max } => {
                write!(f, "el intervalo debe estar entre {min} y {max} minutos")
            }
            Self::Lines { max } => write!(f, "las líneas de chat no pueden superar {max}"),
            Self::NoPlatforms => f.write_str("elige al menos una plataforma"),
            Self::TooManyTimers { max } => write!(f, "admite como máximo {max} temporizadores"),
        }
    }
}

impl Error for TimerError {}

/// Cuenta de un temporizador mientras SYON está abierto: desde cuándo corre el intervalo, las líneas
/// de chat que llegaron y a qué mensaje le toca. Vive en memoria: al reiniciar, empieza de nuevo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimerClock {
    since: Instant,
    lines: u32,
    turn: usize,
    retry_at: Option<Instant>,
}

impl TimerClock {
    /// Cuenta que empieza en `now`: el primer envío es un intervalo completo después, nunca al arrancar.
    pub fn started(now: Instant) -> Self {
        Self {
            since: now,
            lines: 0,
            turn: 0,
            retry_at: None,
        }
    }

    /// Anota una línea de chat de una persona en alguna de las plataformas del temporizador.
    pub fn count_line(&mut self) {
        self.lines = self.lines.saturating_add(1);
    }

    /// Si a `timer` le toca enviar: está activo, pasó su intervalo desde el último envío, llegaron las
    /// líneas que exige y no está esperando para reintentar tras un fallo.
    pub fn is_due(&self, timer: &ChatTimer, now: Instant) -> bool {
        timer.enabled
            && self.remaining(timer, now).is_zero()
            && self.lines_missing(timer) == 0
            && self.retry_at.is_none_or(|at| now >= at)
    }

    /// Lo que falta para que se cumpla el intervalo; cero si ya pasó (aunque falten líneas).
    pub fn remaining(&self, timer: &ChatTimer, now: Instant) -> Duration {
        timer
            .interval()
            .saturating_sub(now.saturating_duration_since(self.since))
    }

    /// Líneas de chat que aún faltan para llegar al mínimo que exige `timer`.
    pub fn lines_missing(&self, timer: &ChatTimer) -> u32 {
        timer.min_lines.saturating_sub(self.lines)
    }

    /// El mensaje que toca enviar ahora; `None` si `timer` no tiene mensajes. Si se editó la lista y
    /// el turno ya no cabe, vuelve a empezar por el primero.
    pub fn next_message<'a>(&self, timer: &'a ChatTimer) -> Option<&'a str> {
        let count = timer.messages.len();
        (count > 0).then(|| timer.messages[self.turn % count].as_str())
    }

    /// El mensaje salió por alguna plataforma: reinicia el intervalo y las líneas y pasa al siguiente.
    pub fn mark_sent(&mut self, now: Instant) {
        self.since = now;
        self.lines = 0;
        self.turn = self.turn.wrapping_add(1);
        self.retry_at = None;
    }

    /// El mensaje no salió por ninguna plataforma: sigue pendiente, pero no se vuelve a intentar hasta
    /// pasado [`TIMER_RETRY_AFTER`], para no insistir en cada ciclo.
    pub fn mark_failed(&mut self, now: Instant) {
        self.retry_at = Some(now + TIMER_RETRY_AFTER);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timer() -> ChatTimer {
        let mut timer = ChatTimer::new("redes");
        timer.messages = vec!["sígueme en redes".into()];
        timer
    }

    fn minutes(value: u64) -> Duration {
        Duration::from_secs(value * 60)
    }

    #[test]
    fn un_temporizador_con_un_mensaje_es_valido_y_el_nuevo_lleva_los_valores_por_defecto() {
        let timer = timer();
        assert_eq!(timer.validate(), Ok(()));
        assert_eq!(timer.interval_minutes, 15);
        assert_eq!(timer.min_lines, 0);
        assert_eq!(timer.platforms, vec![Platform::Kick, Platform::Twitch]);
        assert!(timer.enabled);
    }

    #[test]
    fn exige_nombre_mensajes_y_plataforma() {
        let mut timer = timer();
        timer.name = "   ".into();
        assert_eq!(timer.validate(), Err(TimerError::NameEmpty));

        timer.name = "x".repeat(MAX_TIMER_NAME_CHARS + 1);
        assert_eq!(
            timer.validate(),
            Err(TimerError::NameTooLong {
                max: MAX_TIMER_NAME_CHARS
            })
        );

        let mut timer = self::timer();
        timer.messages.clear();
        assert_eq!(timer.validate(), Err(TimerError::NoMessages));

        let mut timer = self::timer();
        timer.platforms.clear();
        assert_eq!(timer.validate(), Err(TimerError::NoPlatforms));
    }

    #[test]
    fn limita_los_mensajes_en_numero_y_longitud() {
        let mut timer = timer();
        timer.messages = vec!["hola".into(); MAX_TIMER_MESSAGES + 1];
        assert_eq!(
            timer.validate(),
            Err(TimerError::TooManyMessages {
                max: MAX_TIMER_MESSAGES
            })
        );

        timer.messages = vec!["hola".into(), "  \t ".into()];
        assert_eq!(
            timer.validate(),
            Err(TimerError::MessageEmpty { number: 2 })
        );

        timer.messages = vec!["á".repeat(MAX_CHAT_LENGTH)];
        assert_eq!(timer.validate(), Ok(()));
        timer.messages = vec!["hola".into(), "á".repeat(MAX_CHAT_LENGTH + 1)];
        assert_eq!(
            timer.validate(),
            Err(TimerError::MessageTooLong {
                number: 2,
                max: MAX_CHAT_LENGTH
            })
        );
    }

    #[test]
    fn limita_el_intervalo_y_las_lineas() {
        let mut timer = timer();
        for minutes in [MIN_TIMER_INTERVAL_MINUTES, MAX_TIMER_INTERVAL_MINUTES] {
            timer.interval_minutes = minutes;
            assert_eq!(timer.validate(), Ok(()));
        }
        for minutes in [0, MAX_TIMER_INTERVAL_MINUTES + 1] {
            timer.interval_minutes = minutes;
            assert_eq!(
                timer.validate(),
                Err(TimerError::Interval {
                    min: MIN_TIMER_INTERVAL_MINUTES,
                    max: MAX_TIMER_INTERVAL_MINUTES
                })
            );
        }
        timer.interval_minutes = 5;
        timer.min_lines = MAX_TIMER_LINES;
        assert_eq!(timer.validate(), Ok(()));
        timer.min_lines = MAX_TIMER_LINES + 1;
        assert_eq!(
            timer.validate(),
            Err(TimerError::Lines {
                max: MAX_TIMER_LINES
            })
        );
    }

    #[test]
    fn la_lista_limita_la_cantidad_y_rechaza_nombres_repetidos() {
        let list: Vec<_> = (0..MAX_TIMERS)
            .map(|index| ChatTimer {
                name: format!("t{index}"),
                ..timer()
            })
            .collect();
        assert_eq!(validate_timers(&list), Ok(()));

        let mut too_many = list.clone();
        too_many.push(ChatTimer {
            name: "otro".into(),
            ..timer()
        });
        assert_eq!(
            validate_timers(&too_many),
            Err((String::new(), TimerError::TooManyTimers { max: MAX_TIMERS }))
        );

        let repeated = vec![
            ChatTimer {
                name: "Redes".into(),
                ..timer()
            },
            ChatTimer {
                name: " redes ".into(),
                ..timer()
            },
        ];
        assert_eq!(
            validate_timers(&repeated),
            Err((" redes ".into(), TimerError::DuplicateName))
        );
    }

    #[test]
    fn la_lista_dice_cual_temporizador_falla() {
        let mut broken = timer();
        broken.name = "roto".into();
        broken.messages.clear();
        let list = vec![timer(), broken];
        assert_eq!(
            validate_timers(&list),
            Err(("roto".into(), TimerError::NoMessages))
        );
    }

    #[test]
    fn el_primer_envio_es_un_intervalo_completo_despues_de_empezar() {
        let start = Instant::now();
        let timer = timer();
        let clock = TimerClock::started(start);
        assert!(!clock.is_due(&timer, start));
        assert!(!clock.is_due(&timer, start + minutes(14)));
        assert_eq!(clock.remaining(&timer, start + minutes(14)), minutes(1));
        assert!(clock.is_due(&timer, start + minutes(15)));
    }

    #[test]
    fn exige_las_lineas_ademas_del_intervalo() {
        let start = Instant::now();
        let mut timer = timer();
        timer.min_lines = 3;
        let mut clock = TimerClock::started(start);
        let later = start + minutes(20);
        assert!(!clock.is_due(&timer, later));
        assert_eq!(clock.lines_missing(&timer), 3);
        assert!(clock.remaining(&timer, later).is_zero());

        clock.count_line();
        clock.count_line();
        assert!(!clock.is_due(&timer, later));
        clock.count_line();
        assert!(clock.is_due(&timer, later));

        // Las líneas sin intervalo tampoco bastan.
        let mut early = TimerClock::started(start);
        for _ in 0..10 {
            early.count_line();
        }
        assert!(!early.is_due(&timer, start + minutes(1)));
    }

    #[test]
    fn un_temporizador_apagado_nunca_toca() {
        let start = Instant::now();
        let mut timer = timer();
        timer.enabled = false;
        let clock = TimerClock::started(start);
        assert!(!clock.is_due(&timer, start + minutes(60)));
    }

    #[test]
    fn enviar_reinicia_el_intervalo_y_las_lineas() {
        let start = Instant::now();
        let mut timer = timer();
        timer.min_lines = 1;
        let mut clock = TimerClock::started(start);
        clock.count_line();
        let sent_at = start + minutes(15);
        assert!(clock.is_due(&timer, sent_at));

        clock.mark_sent(sent_at);
        assert!(!clock.is_due(&timer, sent_at + minutes(15)));
        clock.count_line();
        assert!(!clock.is_due(&timer, sent_at + minutes(14)));
        assert!(clock.is_due(&timer, sent_at + minutes(15)));
    }

    #[test]
    fn rota_los_mensajes_en_orden_y_vuelve_al_primero() {
        let start = Instant::now();
        let mut timer = timer();
        timer.messages = vec!["uno".into(), "dos".into(), "tres".into()];
        let mut clock = TimerClock::started(start);
        let mut seen = Vec::new();
        for round in 0..4 {
            seen.push(clock.next_message(&timer).unwrap());
            clock.mark_sent(start + minutes(15 * (round + 1)));
        }
        assert_eq!(seen, ["uno", "dos", "tres", "uno"]);
    }

    #[test]
    fn si_se_acorta_la_lista_el_turno_vuelve_a_empezar() {
        let start = Instant::now();
        let mut timer = timer();
        timer.messages = vec!["uno".into(), "dos".into(), "tres".into()];
        let mut clock = TimerClock::started(start);
        clock.mark_sent(start);
        clock.mark_sent(start);
        assert_eq!(clock.next_message(&timer), Some("tres"));

        timer.messages.truncate(2);
        assert_eq!(clock.next_message(&timer), Some("uno"));
        timer.messages.clear();
        assert_eq!(clock.next_message(&timer), None);
    }

    #[test]
    fn tras_un_fallo_sigue_pendiente_pero_espera_para_reintentar() {
        let start = Instant::now();
        let timer = timer();
        let mut clock = TimerClock::started(start);
        let due = start + minutes(15);
        assert!(clock.is_due(&timer, due));

        clock.mark_failed(due);
        assert!(!clock.is_due(&timer, due + TIMER_RETRY_AFTER - Duration::from_secs(1)));
        assert!(clock.is_due(&timer, due + TIMER_RETRY_AFTER));
        // El fallo no avanza el turno ni reinicia el intervalo.
        assert_eq!(clock.next_message(&timer), Some("sígueme en redes"));
    }

    #[test]
    fn los_errores_se_explican_en_espanol() {
        assert_eq!(
            TimerError::Interval { min: 1, max: 1_440 }.to_string(),
            "el intervalo debe estar entre 1 y 1440 minutos"
        );
        assert_eq!(
            TimerError::MessageEmpty { number: 2 }.to_string(),
            "el mensaje 2 está vacío"
        );
    }
}
