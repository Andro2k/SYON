//! Disposición de los widgets de cada pantalla, en `data/layouts/`.

use crate::Engine;
use syon_app::{WidgetLayoutStore as _, WidgetPlacement};
use syon_storage_toml::TomlWidgetLayoutStore;

impl Engine {
    fn widget_layout_store(&self) -> TomlWidgetLayoutStore {
        TomlWidgetLayoutStore::new(self.paths().data_dir().join("layouts"))
    }

    /// La disposición guardada de `screen`. Si no hay o no se puede leer (queda en el registro), vacía:
    /// la pantalla usa la de partida.
    pub fn widget_layout(&self, screen: &str) -> Vec<WidgetPlacement> {
        self.widget_layout_store()
            .load(screen)
            .unwrap_or_else(|error| {
                log::warn!("interfaz: {error}");
                Vec::new()
            })
    }

    /// Guarda la disposición de `screen`; una lista vacía la olvida. Un fallo solo se registra.
    pub fn save_widget_layout(&self, screen: &str, widgets: &[WidgetPlacement]) {
        if let Err(error) = self.widget_layout_store().save(screen, widgets) {
            log::warn!("interfaz: {error}");
        }
    }
}
