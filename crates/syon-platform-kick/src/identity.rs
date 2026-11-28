//! Identidad propia en Kick (diseño 007): el id del usuario que autorizó la sesión, necesario para
//! saber si un chat lo escribió la propia cuenta.

use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

/// Id del usuario que autorizó la sesión de Kick. Es una celda compartida: el conector la lee en cada
/// publicación y quien resuelve la identidad la rellena cuando la tiene, así que el conector no tiene
/// que esperar a la sesión para arrancar. Mientras esté vacía, la autoría propia es desconocida.
///
/// Clonarla comparte la celda. Dos celdas son iguales si guardan el mismo valor en este momento.
#[derive(Debug, Clone, Default)]
pub struct OwnUserId(Arc<AtomicU64>);

impl OwnUserId {
    /// Celda con la identidad desconocida.
    pub fn new() -> Self {
        Self::default()
    }

    /// El id guardado, o `None` mientras no se conozca.
    pub fn get(&self) -> Option<u64> {
        match self.0.load(Ordering::Acquire) {
            0 => None,
            id => Some(id),
        }
    }

    /// Guarda el id. Los ids de Kick son positivos, así que `0` deja la identidad desconocida.
    pub fn set(&self, id: u64) {
        self.0.store(id, Ordering::Release);
    }
}

impl PartialEq for OwnUserId {
    fn eq(&self, other: &Self) -> bool {
        self.get() == other.get()
    }
}

impl Eq for OwnUserId {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empieza_desconocida_y_las_copias_comparten_el_valor() {
        let own = OwnUserId::new();
        let copy = own.clone();
        assert_eq!(own.get(), None);
        copy.set(42);
        assert_eq!(own.get(), Some(42));
        assert_eq!(own, copy);
    }

    #[test]
    fn cero_deja_la_identidad_desconocida() {
        let own = OwnUserId::new();
        own.set(7);
        own.set(0);
        assert_eq!(own.get(), None);
        assert_eq!(own, OwnUserId::new());
    }
}
