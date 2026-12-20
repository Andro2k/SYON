//! Importar la configuración de MiniKick (diseño 030): vista previa y aplicación sobre los almacenes de SYON.
//!
//! Las reglas de fusión son de `syon-app` ([`apply_import`]); esto las conecta con `settings.toml` y con
//! `syon.sqlite3`. La vista previa no escribe nada. La aplicación copia antes `settings.toml` junto a sí mismo y no
//! escribe si el archivo tiene secciones inválidas, porque guardarlo las cambiaría por sus valores por defecto.
//! No arranca el engine: sirve igual desde `syon import minikick` que desde la interfaz, que después llama a
//! [`Engine::reload_settings`](crate::Engine::reload_settings) y [`Engine::reload_rewards`](crate::Engine::reload_rewards).

use std::{
    error::Error,
    ffi::OsString,
    fmt, fs, io,
    path::{Path, PathBuf},
};
use syon_app::{
    ImportOptions, ImportOutcome, ImportPlan, RewardBook, RewardStore, Settings, SettingsStore,
    apply_import, preview_import,
};
use syon_storage_toml::TomlSettingsStore;

pub use syon_import_minikick::ReadError;

/// Sufijo de la copia de `settings.toml` que se hace antes de escribir (diseño 030, D3).
const BACKUP_SUFFIX: &str = ".antes-de-importar";

/// Lee un respaldo de MiniKick y lo traduce a un plan. No toca nada del usuario.
///
/// # Errors
///
/// [`ReadError`] si no se puede leer o no es un respaldo de MiniKick.
pub fn read_minikick(path: &Path) -> Result<ImportPlan, ReadError> {
    syon_import_minikick::read_backup_file(path)
}

/// Por qué no se pudo ver o aplicar la importación. Ninguno de los errores deja el disco a medias salvo el último,
/// que lo dice.
#[derive(Debug)]
pub enum ImportError {
    /// No se pudieron leer los ajustes o las recompensas actuales.
    Load(String),
    /// `settings.toml` o las recompensas tienen partes inválidas: guardar las cambiaría por sus valores por defecto.
    Unsafe(String),
    /// El resultado no pasaría la comprobación de `settings.toml`; no se escribió nada.
    Invalid(String),
    /// No se pudo hacer la copia de `settings.toml`; no se escribió nada.
    Backup(io::Error),
    /// No se pudo guardar. Si los ajustes ya estaban guardados, el texto lo dice.
    Save(String),
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Load(detail) => write!(f, "no se pudo leer la configuración actual: {detail}"),
            Self::Unsafe(detail) => write!(f, "no se importó nada: corrige antes {detail}"),
            Self::Invalid(detail) => {
                write!(
                    f,
                    "no se importó nada: el resultado no sería válido ({detail})"
                )
            }
            Self::Backup(error) => write!(
                f,
                "no se importó nada: no se pudo copiar settings.toml antes de cambiarlo ({error})"
            ),
            Self::Save(detail) => f.write_str(detail),
        }
    }
}

impl Error for ImportError {}

/// Lo que dejó una importación aplicada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportReport {
    /// Cuánto se añadió, sustituyó y omitió por categoría, y los avisos.
    pub outcome: ImportOutcome,
    /// Dónde quedó la copia de `settings.toml`, si se cambiaron los ajustes y el archivo existía.
    pub backup: Option<PathBuf>,
}

/// Cuenta lo que pasaría al importar `plan`, sin escribir nada.
///
/// # Errors
///
/// [`ImportError::Load`] si no se pueden leer los ajustes o las recompensas actuales. `settings_file` es la ruta de
/// `settings.toml`.
pub fn preview_files(
    plan: &ImportPlan,
    options: ImportOptions,
    settings_file: &Path,
    rewards: &dyn RewardStore,
) -> Result<ImportOutcome, ImportError> {
    let (settings, book, _) = current(&TomlSettingsStore::new(settings_file), rewards)?;
    Ok(preview_import(plan, options, &settings, &book))
}

/// Aplica `plan`: copia `settings.toml`, guarda los ajustes y después las recompensas. Solo escribe lo que cambia.
///
/// # Errors
///
/// [`ImportError`]; salvo [`ImportError::Save`] en las recompensas, que ocurre con los ajustes ya guardados, un error
/// deja el disco como estaba.
pub fn import_files(
    plan: &ImportPlan,
    options: ImportOptions,
    settings_file: &Path,
    rewards: &dyn RewardStore,
) -> Result<ImportReport, ImportError> {
    let settings_store = TomlSettingsStore::new(settings_file);
    let (mut settings, mut book, warnings) = current(&settings_store, rewards)?;
    let outcome = apply_import(plan, options, &mut settings, &mut book);
    let mut backup = None;

    if outcome.changes_settings() || outcome.changes_rewards() {
        if let Some(detail) = warnings.settings {
            return Err(ImportError::Unsafe(format!("settings.toml ({detail})")));
        }
        if outcome.changes_rewards()
            && let Some(detail) = warnings.rewards
        {
            return Err(ImportError::Unsafe(format!("las recompensas ({detail})")));
        }
    }
    if outcome.changes_settings() {
        TomlSettingsStore::check(&settings).map_err(ImportError::Invalid)?;
        backup = copy_settings(settings_store.path())?;
        settings_store
            .save(&settings)
            .map_err(|error| ImportError::Save(error.to_string()))?;
    }
    if outcome.changes_rewards() {
        rewards.save(book.mappings()).map_err(|error| {
            let saved = if outcome.changes_settings() {
                "; los ajustes ya se guardaron"
            } else {
                ""
            };
            ImportError::Save(format!(
                "no se pudieron guardar las recompensas: {error}{saved}"
            ))
        })?;
    }
    Ok(ImportReport { outcome, backup })
}

/// Avisos de las lecturas: lo que se descartó y se perdería al guardar.
struct LoadWarnings {
    settings: Option<String>,
    rewards: Option<String>,
}

fn current(
    settings: &dyn SettingsStore,
    rewards: &dyn RewardStore,
) -> Result<(Settings, RewardBook, LoadWarnings), ImportError> {
    let loaded = settings
        .load()
        .map_err(|error| ImportError::Load(error.to_string()))?;
    let rewards = rewards
        .load()
        .map_err(|error| ImportError::Load(error.to_string()))?;
    let warnings = LoadWarnings {
        settings: (!loaded.warnings.is_empty()).then(|| loaded.warnings.join("; ")),
        rewards: (!rewards.warnings.is_empty()).then(|| rewards.warnings.join("; ")),
    };
    let (book, _) = RewardBook::from_mappings(rewards.mappings);
    Ok((loaded.settings, book, warnings))
}

/// Copia `settings.toml` como `settings.toml.antes-de-importar`, sustituyendo una copia anterior. Sin archivo no hay
/// nada que copiar.
fn copy_settings(file: &Path) -> Result<Option<PathBuf>, ImportError> {
    let mut name: OsString = file.file_name().unwrap_or_default().to_owned();
    name.push(BACKUP_SUFFIX);
    let target = file.with_file_name(name);
    match fs::copy(file, &target) {
        Ok(_) => Ok(Some(target)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(ImportError::Backup(error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use syon_app::{ChatCommand, ChatTimer, RewardDisplay, RewardKey, RewardMapping};
    use syon_domain::Platform;
    use syon_storage_sqlite::SqliteRewardStore;

    struct Dir(PathBuf);

    impl Dir {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("syon-import-{}-{n}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn settings(&self) -> PathBuf {
            self.0.join("settings.toml")
        }

        fn settings_store(&self) -> TomlSettingsStore {
            TomlSettingsStore::new(self.settings())
        }

        fn rewards(&self) -> SqliteRewardStore {
            SqliteRewardStore::new(self.0.join("syon.sqlite3"))
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn command(name: &str) -> ChatCommand {
        ChatCommand {
            name: name.into(),
            aliases: Vec::new(),
            response: "hola".into(),
            enabled: true,
            platforms: Vec::new(),
            allowed_roles: Vec::new(),
            pattern: None,
            cooldown_seconds: 0,
        }
    }

    fn plan() -> ImportPlan {
        let reward = RewardMapping::new(
            RewardKey::new(Platform::Kick, "Agua").unwrap(),
            PathBuf::from("agua.mp4"),
            RewardDisplay::default(),
        )
        .unwrap();
        let mut timer = ChatTimer::new("Redes");
        timer.messages = vec!["Sígueme".into()];
        ImportPlan {
            rewards: vec![reward],
            commands: vec![command("redes")],
            timers: vec![timer],
            ..ImportPlan::default()
        }
    }

    #[test]
    fn la_vista_previa_no_escribe_nada() {
        let dir = Dir::new();

        let outcome = preview_files(
            &plan(),
            ImportOptions::default(),
            &dir.settings(),
            &dir.rewards(),
        )
        .unwrap();

        assert_eq!(outcome.rewards.added, 1);
        assert_eq!(outcome.commands.added, 1);
        assert_eq!(outcome.timers.added, 1);
        assert!(!dir.0.join("settings.toml").exists());
        assert!(!dir.0.join("syon.sqlite3").exists());
    }

    #[test]
    fn importar_guarda_ajustes_y_recompensas_y_copia_el_archivo_anterior() {
        let dir = Dir::new();
        let store = dir.settings_store();
        let mut before = Settings::default();
        before.chat.commands.push(command("existente"));
        store.save(&before).unwrap();
        let original = fs::read_to_string(store.path()).unwrap();

        let report = import_files(
            &plan(),
            ImportOptions::default(),
            &dir.settings(),
            &dir.rewards(),
        )
        .unwrap();

        let saved = store.load().unwrap().settings;
        let names: Vec<_> = saved
            .chat
            .commands
            .iter()
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(names, ["existente", "redes"]);
        assert_eq!(saved.chat.timers[0].name, "Redes");
        assert_eq!(dir.rewards().load().unwrap().mappings.len(), 1);
        let backup = report.backup.expect("había un settings.toml que copiar");
        assert!(backup.ends_with("settings.toml.antes-de-importar"));
        assert_eq!(fs::read_to_string(backup).unwrap(), original);
    }

    #[test]
    fn sin_settings_toml_no_hay_copia_y_con_solo_recompensas_no_se_tocan_los_ajustes() {
        let dir = Dir::new();
        let only_rewards = ImportOptions {
            commands: false,
            builtins: false,
            timers: false,
            ..ImportOptions::default()
        };

        let report = import_files(&plan(), only_rewards, &dir.settings(), &dir.rewards()).unwrap();
        assert_eq!(report.backup, None);
        assert!(!dir.0.join("settings.toml").exists());

        let report = import_files(
            &plan(),
            ImportOptions::default(),
            &dir.settings(),
            &dir.rewards(),
        )
        .unwrap();
        assert_eq!(report.backup, None);
        assert!(dir.0.join("settings.toml").exists());
    }

    #[test]
    fn importar_dos_veces_omite_lo_que_ya_esta() {
        let dir = Dir::new();
        import_files(
            &plan(),
            ImportOptions::default(),
            &dir.settings(),
            &dir.rewards(),
        )
        .unwrap();

        let second = import_files(
            &plan(),
            ImportOptions::default(),
            &dir.settings(),
            &dir.rewards(),
        )
        .unwrap();

        assert_eq!(second.outcome.rewards.skipped, 1);
        assert_eq!(second.outcome.commands.skipped, 1);
        assert_eq!(second.outcome.timers.skipped, 1);
        assert!(!second.outcome.changes_settings());
        assert_eq!(second.backup, None);
    }

    #[test]
    fn un_settings_toml_con_secciones_invalidas_no_se_toca() {
        let dir = Dir::new();
        fs::write(dir.0.join("settings.toml"), "[chat]\nprefix = 12\n").unwrap();
        let before = fs::read_to_string(dir.0.join("settings.toml")).unwrap();

        let result = import_files(
            &plan(),
            ImportOptions::default(),
            &dir.settings(),
            &dir.rewards(),
        );

        assert!(
            matches!(result, Err(ImportError::Unsafe(_) | ImportError::Load(_))),
            "{result:?}"
        );
        assert_eq!(
            fs::read_to_string(dir.0.join("settings.toml")).unwrap(),
            before
        );
        assert!(!dir.0.join("settings.toml.antes-de-importar").exists());
    }
}
