//! Historial de notificaciones: los avisos que ya salieron en la esquina de la ventana, por si no se llegaron a ver.
//! Es lógica pura, sin GPUI. Vive en memoria: se vacía al cerrar la aplicación.

use crate::toasts::Toast;
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

/// Cuántas notificaciones se guardan como máximo; al pasar el límite se descarta la más antigua.
pub const MAX_LOGGED: usize = 100;

/// Un aviso guardado, con cuándo salió.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    /// Identificador único dentro de la sesión; no se reutiliza al borrar.
    pub id: u64,
    /// El aviso.
    pub toast: Toast,
    /// Cuándo se guardó.
    pub at: Instant,
}

/// Cuánto hace que ocurrió algo, redondeado para leerlo de un vistazo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Age {
    /// Hace menos de un minuto.
    JustNow,
    /// Hace entre uno y 59 minutos.
    Minutes(u64),
    /// Hace entre una y 23 horas.
    Hours(u64),
    /// Hace un día o más.
    Days(u64),
}

impl Age {
    /// La antigüedad que corresponde a `elapsed`.
    pub fn of(elapsed: Duration) -> Self {
        let seconds = elapsed.as_secs();
        match seconds {
            0..=59 => Self::JustNow,
            60..=3_599 => Self::Minutes(seconds / 60),
            3_600..=86_399 => Self::Hours(seconds / 3_600),
            _ => Self::Days(seconds / 86_400),
        }
    }
}

/// Los avisos guardados, del más antiguo al más nuevo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NotificationLog {
    entries: VecDeque<Notification>,
    next_id: u64,
}

impl NotificationLog {
    /// Guarda un aviso y devuelve su identificador; con el historial lleno descarta el más antiguo.
    pub fn record(&mut self, toast: Toast, at: Instant) -> u64 {
        if self.entries.len() == MAX_LOGGED {
            self.entries.pop_front();
        }
        let id = self.next_id;
        self.next_id += 1;
        self.entries.push_back(Notification { id, toast, at });
        id
    }

    /// Borra un aviso; `false` si ya no estaba.
    pub fn remove(&mut self, id: u64) -> bool {
        let before = self.entries.len();
        self.entries.retain(|entry| entry.id != id);
        self.entries.len() != before
    }

    /// Borra todos los avisos y dice cuántos había.
    pub fn clear(&mut self) -> usize {
        let count = self.entries.len();
        self.entries.clear();
        count
    }

    /// Los avisos guardados, del más nuevo al más antiguo.
    pub fn newest_first(&self) -> impl Iterator<Item = &Notification> {
        self.entries.iter().rev()
    }

    /// Cuántos avisos hay guardados.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// `true` si no hay ninguno.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_avisos_salen_del_mas_nuevo_al_mas_antiguo() {
        let mut log = NotificationLog::default();
        let now = Instant::now();
        let first = log.record(Toast::Updating, now);
        let second = log.record(
            Toast::UpdateAvailable {
                version: "1.0.0".into(),
            },
            now,
        );
        let ids: Vec<u64> = log.newest_first().map(|entry| entry.id).collect();
        assert_eq!(ids, vec![second, first]);
    }

    #[test]
    fn borrar_uno_deja_los_demas_y_no_reutiliza_su_identificador() {
        let mut log = NotificationLog::default();
        let now = Instant::now();
        let first = log.record(Toast::Updating, now);
        let second = log.record(Toast::Updating, now);
        assert!(log.remove(first));
        assert!(!log.remove(first), "ya no estaba");
        assert_eq!(log.len(), 1);
        let third = log.record(Toast::Updating, now);
        assert!(third > second, "los identificadores no se reutilizan");
    }

    #[test]
    fn vaciar_borra_todo_y_dice_cuantos_habia() {
        let mut log = NotificationLog::default();
        let now = Instant::now();
        for _ in 0..3 {
            log.record(Toast::Updating, now);
        }
        assert_eq!(log.clear(), 3);
        assert!(log.is_empty());
        assert_eq!(log.clear(), 0);
    }

    #[test]
    fn con_el_historial_lleno_se_descarta_el_mas_antiguo() {
        let mut log = NotificationLog::default();
        let now = Instant::now();
        let oldest = log.record(Toast::Updating, now);
        for _ in 0..MAX_LOGGED {
            log.record(Toast::Updating, now);
        }
        assert_eq!(log.len(), MAX_LOGGED);
        assert!(log.newest_first().all(|entry| entry.id != oldest));
    }

    #[test]
    fn la_antiguedad_se_redondea_a_la_unidad_mas_grande() {
        let secs = Duration::from_secs;
        assert_eq!(Age::of(secs(0)), Age::JustNow);
        assert_eq!(Age::of(secs(59)), Age::JustNow);
        assert_eq!(Age::of(secs(60)), Age::Minutes(1));
        assert_eq!(Age::of(secs(3_599)), Age::Minutes(59));
        assert_eq!(Age::of(secs(3_600)), Age::Hours(1));
        assert_eq!(Age::of(secs(86_399)), Age::Hours(23));
        assert_eq!(Age::of(secs(86_400)), Age::Days(1));
        assert_eq!(Age::of(secs(3 * 86_400 + 5)), Age::Days(3));
    }
}
