use std::time::Duration;

const MIN_DELAY: Duration = Duration::from_secs(1);
const MAX_DELAY: Duration = Duration::from_secs(30);
/// Tiempo que una conexión debe durar para darla por estable (véase [`Backoff::reset_if_stable`]).
pub const STABLE_AFTER: Duration = Duration::from_secs(30);

/// Espera creciente entre reconexiones: 1 s, 2 s, 4 s... hasta 30 s.
///
/// Es lógica pura: quien la usa decide cómo esperar. Tras una conexión estable hay que llamar a
/// [`Backoff::reset_if_stable`] para que la próxima caída empiece otra vez en 1 s. No se reinicia
/// al conectar, sino al comprobar cuánto duró: una conexión que se cae nada más lograrse haría
/// reintentar cada segundo para siempre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backoff {
    next: Duration,
    attempt: u32,
}

impl Backoff {
    /// Crea una espera que empieza en 1 s.
    pub fn new() -> Self {
        Self {
            next: MIN_DELAY,
            attempt: 0,
        }
    }

    /// Devuelve la espera de este intento y prepara la siguiente, que dobla la actual sin pasar de 30 s.
    pub fn next_delay(&mut self) -> Duration {
        let delay = self.next;
        self.next = (self.next * 2).min(MAX_DELAY);
        self.attempt = self.attempt.saturating_add(1);
        delay
    }

    /// Número de esperas pedidas desde el último `reset`.
    pub fn attempt(&self) -> u32 {
        self.attempt
    }

    /// Vuelve a la espera inicial tras una conexión lograda.
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Reinicia la espera solo si la conexión que acaba de terminar duró `connected_for`, al menos
    /// `stable_after` (normalmente [`STABLE_AFTER`]). Una conexión que cae enseguida deja la espera
    /// creciendo, para no reconectar sin pausa contra un servidor que la corta al instante.
    pub fn reset_if_stable(&mut self, connected_for: Duration, stable_after: Duration) {
        if connected_for >= stable_after {
            self.reset();
        }
    }
}

impl Default for Backoff {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_espera_se_dobla_hasta_el_tope() {
        let mut backoff = Backoff::new();
        let secs: Vec<u64> = (0..8).map(|_| backoff.next_delay().as_secs()).collect();
        assert_eq!(secs, [1, 2, 4, 8, 16, 30, 30, 30]);
    }

    #[test]
    fn reset_vuelve_a_empezar_y_pone_el_contador_a_cero() {
        let mut backoff = Backoff::new();
        backoff.next_delay();
        backoff.next_delay();
        assert_eq!(backoff.attempt(), 2);
        backoff.reset();
        assert_eq!(backoff.attempt(), 0);
        assert_eq!(backoff.next_delay(), Duration::from_secs(1));
    }

    #[test]
    fn una_conexion_estable_reinicia_la_espera() {
        let mut backoff = Backoff::new();
        backoff.next_delay();
        backoff.next_delay();
        backoff.reset_if_stable(STABLE_AFTER, STABLE_AFTER);
        assert_eq!(backoff.attempt(), 0);
        assert_eq!(backoff.next_delay(), Duration::from_secs(1));
    }

    #[test]
    fn una_conexion_que_cae_enseguida_no_reinicia_la_espera() {
        let mut backoff = Backoff::new();
        backoff.next_delay();
        backoff.next_delay();
        backoff.reset_if_stable(STABLE_AFTER - Duration::from_millis(1), STABLE_AFTER);
        assert_eq!(backoff.attempt(), 2);
        assert_eq!(backoff.next_delay(), Duration::from_secs(4));
    }
}
