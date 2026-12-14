//! Adaptador de [`SettingsStore`](syon_app::SettingsStore) sobre un archivo `settings.toml`.

#![warn(missing_docs)]

mod format;
mod store;
mod widget_layout;

pub use store::TomlSettingsStore;
pub use widget_layout::TomlWidgetLayoutStore;
