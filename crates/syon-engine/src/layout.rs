//! Migración de `~/.SYON` desde la disposición anterior a ADR-0048. Se puede llamar en cada arranque: lo
//! que ya se movió no se vuelve a tocar.

use crate::AppPaths;
use std::{fs, io};
use syon_app::OverlayToken;
use syon_storage_credentials::TomlCredentialStore;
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
    migrate_overlay_token(paths, &mut notes);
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

/// Pasa `data/overlay-token` a la sección `[overlay]` de `credentials.toml` y borra el archivo suelto.
fn migrate_overlay_token(paths: &AppPaths, notes: &mut Vec<LayoutNote>) {
    let legacy = paths.data_dir().join("overlay-token");
    let text = match fs::read_to_string(&legacy) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return,
        Err(error) => return notes.push(kept("overlay-token", &error.to_string())),
    };
    let store = TomlCredentialStore::new(paths.credentials_file());
    let saved = match store.overlay_token() {
        Ok(Some(_)) => Ok(()),
        // Un token que no es válido no se copia: el overlay creará otro.
        Ok(None) => match OverlayToken::new(text.trim().to_owned()) {
            Ok(token) => store.save_overlay_token(token.expose_secret()),
            Err(_) => Ok(()),
        },
        Err(error) => Err(error),
    };
    match saved
        .map_err(|error| error.to_string())
        .and_then(|()| fs::remove_file(&legacy).map_err(|error| error.to_string()))
    {
        Ok(()) => notes.push(LayoutNote {
            warning: false,
            message: "datos: el token del overlay ahora está en credentials.toml".to_owned(),
        }),
        Err(error) => notes.push(kept("overlay-token", &error)),
    }
}

/// Aviso de un archivo antiguo que se quedó donde estaba.
fn kept(name: &str, reason: &str) -> LayoutNote {
    LayoutNote {
        warning: true,
        message: format!("datos: {name} no se migró y se conserva: {reason}"),
    }
}
