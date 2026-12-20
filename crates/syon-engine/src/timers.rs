use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};
use syon_app::{ChatTimer, TimerClock};
use syon_domain::Platform;

/// Tablero de temporizadores compartido entre el trabajador de chat, que lo mueve, y el engine, que lo
/// consulta para la pantalla.
pub(crate) type SharedTimers = Arc<Mutex<TimerBoard>>;

/// Bloquea el tablero aunque otro hilo haya entrado en pánico con él tomado: los datos son contadores.
pub(crate) fn lock(board: &SharedTimers) -> MutexGuard<'_, TimerBoard> {
    board.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Cómo va un temporizador, para mostrarlo en la lista de la pantalla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimerStatus {
    /// Nombre del temporizador.
    pub name: String,
    /// Si está activo; uno apagado no cuenta tiempo.
    pub enabled: bool,
    /// Lo que falta para que se cumpla el intervalo; cero si ya pasó.
    pub remaining: Duration,
    /// Líneas de chat que aún faltan para llegar al mínimo que exige.
    pub lines_missing: u32,
}

/// Un temporizador al que le toca enviar ahora.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DueTimer {
    pub name: String,
    pub platforms: Vec<Platform>,
    pub text: String,
}

/// Las cuentas en memoria de los temporizadores activos, una por nombre. Al apagar un temporizador se
/// olvida su cuenta, así que al volver a encenderlo espera un intervalo completo; al editarlo conserva la
/// suya, y al cambiarle el nombre empieza de nuevo.
#[derive(Default)]
pub(crate) struct TimerBoard {
    clocks: HashMap<String, TimerClock>,
}

impl TimerBoard {
    /// Alinea las cuentas con la lista actual: crea la de los activos que no la tienen y quita las de los
    /// apagados o borrados. Se llama antes de cada decisión, porque los ajustes pueden cambiar al vuelo.
    pub(crate) fn sync(&mut self, timers: &[ChatTimer], now: Instant) {
        self.clocks.retain(|key, _| {
            timers
                .iter()
                .any(|timer| timer.enabled && key_of(&timer.name) == *key)
        });
        for timer in timers.iter().filter(|timer| timer.enabled) {
            self.clocks
                .entry(key_of(&timer.name))
                .or_insert_with(|| TimerClock::started(now));
        }
    }

    /// Anota una línea de chat de una persona en `platform` en cada temporizador que envía ahí.
    pub(crate) fn count_line(&mut self, timers: &[ChatTimer], platform: Platform) {
        for timer in timers
            .iter()
            .filter(|timer| timer.platforms.contains(&platform))
        {
            if let Some(clock) = self.clocks.get_mut(&key_of(&timer.name)) {
                clock.count_line();
            }
        }
    }

    /// Los temporizadores a los que les toca enviar, con el mensaje que sale y las plataformas elegidas.
    pub(crate) fn due(&self, timers: &[ChatTimer], now: Instant) -> Vec<DueTimer> {
        timers
            .iter()
            .filter_map(|timer| {
                let clock = self.clocks.get(&key_of(&timer.name))?;
                if !clock.is_due(timer, now) {
                    return None;
                }
                Some(DueTimer {
                    name: timer.name.clone(),
                    platforms: timer.platforms.clone(),
                    text: clock.next_message(timer)?.trim().to_owned(),
                })
            })
            .collect()
    }

    /// El mensaje salió por alguna plataforma: reinicia la cuenta y pasa al siguiente mensaje.
    pub(crate) fn mark_sent(&mut self, name: &str, now: Instant) {
        if let Some(clock) = self.clocks.get_mut(&key_of(name)) {
            clock.mark_sent(now);
        }
    }

    /// El mensaje no salió por ninguna plataforma: sigue pendiente y se reintenta más tarde.
    pub(crate) fn mark_failed(&mut self, name: &str, now: Instant) {
        if let Some(clock) = self.clocks.get_mut(&key_of(name)) {
            clock.mark_failed(now);
        }
    }

    /// Cómo va cada temporizador de `timers`. Uno activo que aún no tiene cuenta (se acaba de crear)
    /// aparece con su intervalo entero por delante.
    pub(crate) fn status(&self, timers: &[ChatTimer], now: Instant) -> Vec<TimerStatus> {
        timers
            .iter()
            .map(|timer| {
                let clock = self
                    .clocks
                    .get(&key_of(&timer.name))
                    .filter(|_| timer.enabled);
                TimerStatus {
                    name: timer.name.clone(),
                    enabled: timer.enabled,
                    remaining: clock
                        .map_or_else(|| timer.interval(), |clock| clock.remaining(timer, now)),
                    lines_missing: clock
                        .map_or(timer.min_lines, |clock| clock.lines_missing(timer)),
                }
            })
            .collect()
    }
}

fn key_of(name: &str) -> String {
    name.trim().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timer(name: &str, messages: &[&str]) -> ChatTimer {
        let mut timer = ChatTimer::new(name);
        timer.messages = messages.iter().map(|text| (*text).to_owned()).collect();
        timer
    }

    fn minutes(value: u64) -> Duration {
        Duration::from_secs(value * 60)
    }

    #[test]
    fn no_envia_al_arrancar_sino_un_intervalo_despues() {
        let start = Instant::now();
        let timers = vec![timer("redes", &["hola"])];
        let mut board = TimerBoard::default();
        board.sync(&timers, start);
        assert!(board.due(&timers, start).is_empty());
        assert!(board.due(&timers, start + minutes(14)).is_empty());
        let due = board.due(&timers, start + minutes(15));
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].text, "hola");
        assert_eq!(due[0].platforms, vec![Platform::Kick, Platform::Twitch]);
    }

    #[test]
    fn rota_los_mensajes_tras_cada_envio() {
        let start = Instant::now();
        let timers = vec![timer("redes", &["uno", "dos"])];
        let mut board = TimerBoard::default();
        board.sync(&timers, start);
        let first = start + minutes(15);
        assert_eq!(board.due(&timers, first)[0].text, "uno");
        board.mark_sent("redes", first);
        let second = first + minutes(15);
        assert_eq!(board.due(&timers, second)[0].text, "dos");
        board.mark_sent("redes", second);
        assert_eq!(board.due(&timers, second + minutes(15))[0].text, "uno");
    }

    #[test]
    fn solo_cuenta_las_lineas_de_las_plataformas_del_temporizador() {
        let start = Instant::now();
        let mut only_twitch = timer("twitch", &["hola"]);
        only_twitch.platforms = vec![Platform::Twitch];
        only_twitch.min_lines = 2;
        let timers = vec![only_twitch];
        let mut board = TimerBoard::default();
        board.sync(&timers, start);
        let later = start + minutes(20);

        board.count_line(&timers, Platform::Kick);
        board.count_line(&timers, Platform::Kick);
        assert!(board.due(&timers, later).is_empty());
        board.count_line(&timers, Platform::Twitch);
        assert!(board.due(&timers, later).is_empty());
        board.count_line(&timers, Platform::Twitch);
        assert_eq!(board.due(&timers, later).len(), 1);
    }

    #[test]
    fn un_temporizador_apagado_no_envia_y_al_encenderlo_espera_un_intervalo_entero() {
        let start = Instant::now();
        let mut timers = vec![timer("redes", &["hola"])];
        let mut board = TimerBoard::default();
        board.sync(&timers, start);

        timers[0].enabled = false;
        let later = start + minutes(60);
        board.sync(&timers, later);
        assert!(board.due(&timers, later).is_empty());

        timers[0].enabled = true;
        board.sync(&timers, later);
        assert!(board.due(&timers, later).is_empty());
        assert_eq!(board.due(&timers, later + minutes(15)).len(), 1);
    }

    #[test]
    fn editar_conserva_la_cuenta_y_borrar_la_olvida() {
        let start = Instant::now();
        let mut timers = vec![timer("Redes", &["hola"])];
        let mut board = TimerBoard::default();
        board.sync(&timers, start);

        timers[0].interval_minutes = 10;
        timers[0].name = "redes".into();
        board.sync(&timers, start + minutes(5));
        assert_eq!(board.due(&timers, start + minutes(10)).len(), 1);

        board.sync(&[], start + minutes(10));
        assert!(board.status(&[], start).is_empty());
        board.sync(&timers, start + minutes(10));
        assert!(board.due(&timers, start + minutes(10)).is_empty());
    }

    #[test]
    fn un_fallo_deja_el_temporizador_pendiente_con_espera() {
        let start = Instant::now();
        let timers = vec![timer("redes", &["hola"])];
        let mut board = TimerBoard::default();
        board.sync(&timers, start);
        let due_at = start + minutes(15);
        board.mark_failed("redes", due_at);
        assert!(
            board
                .due(&timers, due_at + Duration::from_secs(5))
                .is_empty()
        );
        assert_eq!(board.due(&timers, due_at + minutes(1)).len(), 1);
    }

    #[test]
    fn el_estado_dice_cuanto_falta_y_cuantas_lineas() {
        let start = Instant::now();
        let mut counted = timer("redes", &["hola"]);
        counted.min_lines = 4;
        let mut off = timer("apagado", &["hola"]);
        off.enabled = false;
        let timers = vec![counted, off, timer("nuevo", &["hola"])];
        let mut board = TimerBoard::default();
        board.sync(&timers[..1], start);
        board.count_line(&timers, Platform::Kick);

        let status = board.status(&timers, start + minutes(10));
        assert_eq!(status[0].remaining, minutes(5));
        assert_eq!(status[0].lines_missing, 3);
        assert!(status[0].enabled);
        assert!(!status[1].enabled);
        assert_eq!(status[1].remaining, minutes(15));
        // Aún sin cuenta: el intervalo entero.
        assert_eq!(status[2].remaining, minutes(15));
    }
}
