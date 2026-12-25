//! El dispositivo de salida elegido para un audio, compartido con quien lo reproduce.

use std::sync::{Arc, Mutex, PoisonError};

/// Nombre del dispositivo de salida; sin nombre, el predeterminado del sistema. Los clones comparten el valor, así que
/// un cambio vale para lo siguiente que suene.
#[derive(Debug, Clone, Default)]
pub struct OutputSelection(Arc<Mutex<String>>);

impl OutputSelection {
    /// Empieza en `name`; vacío es el predeterminado.
    #[must_use]
    pub fn new(name: &str) -> Self {
        let selection = Self::default();
        selection.set(name);
        selection
    }

    /// Cambia la elección.
    pub fn set(&self, name: &str) {
        name.trim()
            .clone_into(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner));
    }

    /// El dispositivo elegido, o `None` para el predeterminado.
    #[must_use]
    pub fn get(&self) -> Option<String> {
        let name = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        (!name.is_empty()).then(|| name.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_nombre_vacio_es_el_predeterminado_y_los_clones_comparten_el_valor() {
        let selection = OutputSelection::new("  ");
        let player = selection.clone();
        assert_eq!(player.get(), None);
        selection.set("Altavoces");
        assert_eq!(player.get().as_deref(), Some("Altavoces"));
    }
}
