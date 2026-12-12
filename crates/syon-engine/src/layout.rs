//! Migración de `~/.SYON` desde la disposición anterior a ADR-0048. Se puede llamar en cada arranque: lo
//! que ya se movió no se vuelve a tocar.

use crate::AppPaths;
use syon_storage_sqlite::{LegacyDatabase, migrate_legacy};

/// Algo que la migración hizo o no pudo hacer. No incluye secretos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutNote {
    /// Verdadero si algo se quedó sin migrar y conviene revisarlo.
    pub warning: bool,
    /// Texto en español, listo para mostrar.
    pub message: String,
}

impl LayoutNote {
    pub(crate) fn log(&self) {
        let level = if self.warning {
            log::Level::Warn
        } else {
            log::Level::Info
        };
        log::log!(level, "{}", self.message);
    }
}

/// Lleva los archivos antiguos a su sitio actual. Nunca falla: lo que no pueda mover se queda donde está y
/// sale como aviso.
pub fn migrate_layout(paths: &AppPaths) -> Vec<LayoutNote> {
    let mut notes = Vec::new();
    migrate_databases(paths, &mut notes);
    notes
}

fn migrate_databases(paths: &AppPaths, notes: &mut Vec<LayoutNote>) {
    for (name, kind) in [
        ("music.sqlite3", LegacyDatabase::Music),
        ("rewards.sqlite3", LegacyDatabase::Rewards),
        ("widgets.sqlite3", LegacyDatabase::Widgets),
    ] {
        let legacy = paths.data_dir().join(name);
        match migrate_legacy(&paths.database_file(), &legacy, kind) {
            Ok(None) => {}
            Ok(Some(_)) => notes.push(LayoutNote {
                warning: false,
                message: format!(
                    "datos: {name} pasó a syon.sqlite3 y quedó como respaldo con la extensión .bak"
                ),
            }),
            Err(error) => notes.push(LayoutNote {
                warning: true,
                message: format!("datos: {name} no se migró y se conserva: {error}"),
            }),
        }
    }
}
