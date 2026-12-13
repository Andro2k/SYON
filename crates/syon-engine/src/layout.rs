//! Migración de `~/.SYON` desde la disposición anterior a ADR-0048. Se puede llamar en cada arranque: lo
//! que ya se movió no se vuelve a tocar.

use crate::AppPaths;
use std::{fs, io, path::Path};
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
    let mut notes = migrate_logs(paths);
    notes.extend(migrate_data(paths));
    notes
}

/// Mueve el registro a `logs/`. Se llama antes de instalar el registro: después, el archivo nuevo ya
/// existiría y el antiguo no se podría mover.
pub(crate) fn migrate_logs(paths: &AppPaths) -> Vec<LayoutNote> {
    let mut notes = Vec::new();
    for name in ["syon.log", "syon.log.1"] {
        move_file(
            &paths.data_dir().join(name),
            &paths.logs_dir().join(name),
            &mut notes,
        );
    }
    notes
}

/// Todo lo demás; no toca el registro.
pub(crate) fn migrate_data(paths: &AppPaths) -> Vec<LayoutNote> {
    let mut notes = Vec::new();
    move_file(
        &paths.data_dir().join("webhooks.toml"),
        &paths.webhooks_file(),
        &mut notes,
    );
    migrate_cache(paths, &mut notes);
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

/// Reordena la caché: `images` a `emotes` (con los GIF aparte en `gifs`), y el modelo y las voces bajo
/// `tts/`.
fn migrate_cache(paths: &AppPaths, notes: &mut Vec<LayoutNote>) {
    let cache = paths.cache_dir();
    // Los GIF estaban dentro de `images`: salen antes de renombrarla.
    move_file(
        &cache.join("images").join("giphy"),
        &cache.join("gifs"),
        notes,
    );
    move_file(&cache.join("images"), &cache.join("emotes"), notes);
    move_file(
        &cache.join("voices"),
        &cache.join("tts").join("voices"),
        notes,
    );

    let models = cache.join("models");
    let old = models.join("supertonic-3-int8-2026-05-11");
    let model = cache.join("tts").join("model");
    let pending = old.exists() && !model.exists();
    move_file(&old, &model, notes);
    if pending && model.exists() {
        // El modelo no los necesita; si ya no están, no hay nada que hacer.
        for name in ["LICENSE", "README.md"] {
            let _ = fs::remove_file(model.join(name));
        }
    }
    // Solo se borra si quedó vacía.
    let _ = fs::remove_dir(models);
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

/// Mueve `old` a `new` si `old` existe. Un destino que ya existe no se pisa. También mueve carpetas.
fn move_file(old: &Path, new: &Path, notes: &mut Vec<LayoutNote>) {
    if !old.exists() {
        return;
    }
    let name = old.file_name().unwrap_or_default().to_string_lossy();
    if new.exists() {
        return notes.push(kept(&name, "ya existe en su sitio nuevo"));
    }
    let moved = new
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::rename(old, new));
    match moved {
        Ok(()) => notes.push(LayoutNote {
            warning: false,
            message: format!("datos: {name} se movió a su sitio nuevo"),
        }),
        Err(error) => notes.push(kept(&name, &error.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use syon_storage_credentials::TomlCredentialStore;

    #[test]
    fn the_old_cache_moves_under_its_new_names() {
        let root = std::env::temp_dir().join(format!("syon-layout-cache-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let paths = AppPaths::under(&root);
        let cache = paths.cache_dir();
        let model = "models/supertonic-3-int8-2026-05-11";
        for file in [
            "images/giphy/a.gif".to_owned(),
            "images/kick/1.png".to_owned(),
            "voices/bank.bin".to_owned(),
            format!("{model}/vocoder.int8.onnx"),
            format!("{model}/LICENSE"),
        ] {
            let path = cache.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"x").unwrap();
        }

        assert!(migrate_layout(&paths).iter().all(|note| !note.warning));

        for file in [
            "gifs/a.gif",
            "emotes/kick/1.png",
            "tts/voices/bank.bin",
            "tts/model/vocoder.int8.onnx",
        ] {
            assert!(cache.join(file).is_file(), "{file}");
        }
        assert!(!cache.join("tts/model/LICENSE").exists());
        assert!(!cache.join("models").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn an_old_layout_moves_once_and_keeps_secrets() {
        let root = std::env::temp_dir().join(format!("syon-layout-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let paths = AppPaths::under(&root);
        fs::create_dir_all(paths.data_dir()).unwrap();
        let token = "0123456789abcdef0123456789abcdef";
        for (name, content) in [
            ("syon.log", "linea"),
            ("webhooks.toml", "schema_version = 1\n"),
            ("overlay-token", token),
        ] {
            fs::write(paths.data_dir().join(name), content).unwrap();
        }

        assert!(migrate_layout(&paths).iter().all(|note| !note.warning));

        assert_eq!(fs::read_to_string(paths.log_file()).unwrap(), "linea");
        assert!(paths.webhooks_file().is_file());
        let store = TomlCredentialStore::new(paths.credentials_file());
        assert_eq!(store.overlay_token().unwrap().as_deref(), Some(token));
        assert!(!paths.data_dir().join("overlay-token").exists());
        assert!(!paths.database_file().exists());
        assert!(migrate_layout(&paths).is_empty());
        let _ = fs::remove_dir_all(&root);
    }
}
