//! Adaptador de importación de MiniKick ([diseño 030](../../../docs/designs/030-importar-configuracion-de-minikick.md)).
//!
//! Lee el respaldo JSON que exporta MiniKick (`MiniKick_Backup_<fecha>.json`) y devuelve un [`ImportPlan`] con lo que
//! SYON puede aprovechar: recompensas, comandos propios y reglas de los comandos integrados. No toca nada del
//! usuario: aplicar el plan es trabajo del engine. La lectura es tolerante: ignora las claves que no conoce y omite,
//! con su motivo, lo que no vale, en lugar de fallar por un solo elemento.

mod commands;
mod fields;
mod rewards;
mod timers;

use serde_json::Value;
use std::{
    error::Error,
    fmt, fs,
    io::{self, Read},
    path::{Path, PathBuf},
};
use syon_app::{ImportPlan, LeftOut, LeftOutKind};

/// Familia de versiones de MiniKick con la que se probó el formato (la muestra es la 1.6.9).
const KNOWN_VERSION_PREFIX: &str = "1.6.";
/// Tamaño máximo del archivo. El de muestra pesa 1,1 MB, casi todo miniaturas; un archivo mucho mayor no es un respaldo.
pub const MAX_BACKUP_BYTES: u64 = 64 * 1024 * 1024;
/// Bloques que SYON no importa y el motivo de cada uno (diseño 030, «Qué no se importa»).
const LEFT_OUT: [(&str, LeftOutKind); 7] = [
    ("settings", LeftOutKind::Settings),
    ("widgets", LeftOutKind::Widgets),
    ("playlists", LeftOutKind::Playlists),
    ("alerts", LeftOutKind::Alerts),
    ("spam_filters", LeftOutKind::SpamFilters),
    ("schedules", LeftOutKind::Schedules),
    ("webhook_endpoints", LeftOutKind::Webhooks),
];

/// Por qué no se pudo leer el respaldo.
#[derive(Debug)]
pub enum ReadError {
    /// No se pudo abrir o leer el archivo.
    Io {
        /// Ruta del archivo.
        path: PathBuf,
        /// Error del sistema operativo.
        source: io::Error,
    },
    /// El archivo supera [`MAX_BACKUP_BYTES`].
    TooLarge {
        /// Ruta del archivo.
        path: PathBuf,
    },
    /// El contenido no es JSON.
    NotJson(String),
    /// Es JSON, pero no un respaldo de MiniKick (`_metadata.app` falta o es otra aplicación).
    NotMiniKick(Option<String>),
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => {
                write!(f, "no se pudo leer {}: {source}", path.display())
            }
            Self::TooLarge { path } => write!(
                f,
                "{} supera los {} MB: no parece un respaldo de MiniKick",
                path.display(),
                MAX_BACKUP_BYTES / (1024 * 1024)
            ),
            Self::NotJson(detail) => write!(f, "el archivo no es JSON válido: {detail}"),
            Self::NotMiniKick(Some(app)) => {
                write!(f, "el archivo es un respaldo de «{app}», no de MiniKick")
            }
            Self::NotMiniKick(None) => {
                f.write_str("el archivo no es un respaldo de MiniKick: no declara `_metadata.app`")
            }
        }
    }
}

impl Error for ReadError {}

/// Lee el respaldo de `path`. No lo modifica.
///
/// # Errors
///
/// [`ReadError`] si no se puede leer, pesa demasiado, no es JSON o no es de MiniKick.
pub fn read_backup_file(path: &Path) -> Result<ImportPlan, ReadError> {
    let io_error = |source| ReadError::Io {
        path: path.to_path_buf(),
        source,
    };
    let file = fs::File::open(path).map_err(io_error)?;
    let mut json = String::new();
    // Un byte de más permite distinguir «justo el máximo» de «lo supera» sin leer un archivo enorme entero.
    file.take(MAX_BACKUP_BYTES + 1)
        .read_to_string(&mut json)
        .map_err(io_error)?;
    if json.len() as u64 > MAX_BACKUP_BYTES {
        return Err(ReadError::TooLarge {
            path: path.to_path_buf(),
        });
    }
    read_backup(&json)
}

/// Interpreta el texto de un respaldo de MiniKick.
///
/// # Errors
///
/// [`ReadError::NotJson`] o [`ReadError::NotMiniKick`] si el texto no es un respaldo de MiniKick.
pub fn read_backup(json: &str) -> Result<ImportPlan, ReadError> {
    let root: Value =
        serde_json::from_str(json).map_err(|error| ReadError::NotJson(error.to_string()))?;
    let metadata = root.get("_metadata");
    let app = metadata.and_then(|metadata| fields::text(metadata, "app"));
    if !app
        .as_deref()
        .is_some_and(|app| app.eq_ignore_ascii_case("minikick"))
    {
        return Err(ReadError::NotMiniKick(app));
    }

    let mut plan = ImportPlan {
        source_version: metadata.and_then(|metadata| fields::text(metadata, "version")),
        ..ImportPlan::default()
    };
    // MiniKick la escribe con una «v» delante («v1.6.9»).
    if let Some(version) = &plan.source_version
        && !version
            .trim_start_matches(['v', 'V'])
            .starts_with(KNOWN_VERSION_PREFIX)
    {
        plan.warnings.push(format!(
            "el respaldo es de la versión {version} de MiniKick y el formato se probó con la {KNOWN_VERSION_PREFIX}x: \
             revisa el resultado"
        ));
    }
    if let Some(block) = root.get("rewards") {
        rewards::read(block, &mut plan);
    }
    if let Some(block) = root.get("commands") {
        commands::read(block, &mut plan);
    }
    if let Some(block) = root.get("timers") {
        timers::read(block, &mut plan);
    }
    for (key, kind) in LEFT_OUT {
        let count = root.get(key).map_or(0, |block| fields::items(block).len());
        if count > 0 {
            plan.left_out.push(LeftOut { kind, count });
        }
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use syon_app::{
        BuiltinCommand, ImportCategory, ImportOptions, RewardBook, Settings, Tally, apply_import,
    };

    /// Respaldo sintético: la forma del de muestra, sin datos de nadie.
    fn backup() -> Value {
        json!({
            "_metadata": {"app": "MiniKick", "version": "v1.6.9", "exported_at": "2026-12-19T11:26:03+00:00"},
            "settings": {"giphy_api_key": "SECRETO-DE-PRUEBA", "youtube_cookie_source": "chrome", "volume": 70},
            "rewards": {
                "kick:Hidratarse": {"platform": "kick", "name": "Hidratarse", "filepath": "C:/Users/x/agua.png",
                 "volume": 0.8, "scale": 1.0, "pos_x": 10, "pos_y": 20, "is_random_pos": false,
                 "thumbnail_bytes": "AAAA"},
                "twitch:Hidratarse": {"platform": "twitch", "name": "Hidratarse", "filepath": "C:/Users/x/agua.png"},
                "youtube:Otra": {"platform": "youtube", "name": "Otra", "filepath": "C:/Users/x/otra.png"}
            },
            "commands": [
                {"trigger": "!redes", "aliases": ["!social"], "response": "Sígueme", "permission": "everyone"},
                {"trigger": "!sr", "response": "[PLUGIN_MUSIC_SR]", "permission": "everyone", "cooldown": 10},
                {"trigger": "!ttsmute", "response": "[PLUGIN_CHAT_TTS_MUTE]"}
            ],
            "spam_filters": [{"id": 1}, {"id": 2}],
            "timers": [{"id": 1, "name": "Agua", "messages": ["Bebe agua"], "interval_online": 15, "chat_lines": 0}],
            "schedules": [{"id": 1}],
            "widgets": [{"id": 1}, {"id": 2}, {"id": 3}],
            "playlists": [{"name": "Lista"}],
            "alerts": [{"id": 1}],
            "webhook_endpoints": [{"url": "enc:v1:xxxx"}]
        })
    }

    #[test]
    fn lee_recompensas_comandos_e_integrados_y_cuenta_lo_que_deja_fuera() {
        let plan = read_backup(&backup().to_string()).unwrap();

        assert_eq!(plan.source_version.as_deref(), Some("v1.6.9"));
        assert_eq!(plan.rewards.len(), 2);
        assert_eq!(plan.commands.len(), 1);
        assert_eq!(plan.builtins.len(), 1);
        assert_eq!(plan.timers.len(), 1);
        assert_eq!(plan.builtins[0].0, BuiltinCommand::Request);
        assert!(plan.warnings.is_empty());
        // La recompensa de YouTube y el complemento sin equivalente quedan como incidencias con su motivo.
        assert_eq!(plan.issues.len(), 2);
        let left_out: Vec<_> = plan.left_out.iter().map(|l| (l.kind, l.count)).collect();
        assert!(left_out.contains(&(LeftOutKind::Settings, 3)));
        assert!(left_out.contains(&(LeftOutKind::Widgets, 3)));
        assert!(left_out.contains(&(LeftOutKind::SpamFilters, 2)));
        assert!(left_out.iter().all(|(_, count)| *count > 0));
        assert!(left_out.contains(&(LeftOutKind::Webhooks, 1)));
    }

    #[test]
    fn ningun_secreto_del_respaldo_llega_al_plan() {
        let plan = read_backup(&backup().to_string()).unwrap();
        let text = format!("{plan:?}");
        assert!(!text.contains("SECRETO-DE-PRUEBA"));
        assert!(!text.contains("enc:v1"));
    }

    #[test]
    fn el_plan_se_aplica_con_las_reglas_de_syon() {
        let plan = read_backup(&backup().to_string()).unwrap();
        let mut settings = Settings::default();
        let mut book = RewardBook::default();

        let outcome = apply_import(&plan, ImportOptions::default(), &mut settings, &mut book);

        assert_eq!(
            outcome.rewards,
            Tally {
                added: 2,
                replaced: 0,
                skipped: 0
            }
        );
        assert_eq!(
            outcome.commands,
            Tally {
                added: 1,
                replaced: 0,
                skipped: 0
            }
        );
        assert_eq!(
            outcome.builtins,
            Tally {
                added: 1,
                replaced: 0,
                skipped: 0
            }
        );
        assert_eq!(outcome.timers.added, 1);
        // `sr` es el nombre propio del comando de música: no queda como alias de sí mismo.
        let request = &settings.chat.builtins[&BuiltinCommand::Request];
        assert!(request.aliases.is_empty());
        assert_eq!(request.cooldown_seconds, 10);
        assert!(
            plan.issues
                .iter()
                .all(|issue| issue.category != ImportCategory::Commands)
        );
    }

    #[test]
    fn ignora_las_claves_desconocidas_y_los_bloques_ausentes() {
        let json = json!({"_metadata": {"app": "minikick"}, "algo_nuevo": [1, 2, 3]});
        let plan = read_backup(&json.to_string()).unwrap();
        assert_eq!(plan, ImportPlan::default());
    }

    #[test]
    fn una_version_desconocida_avisa_pero_sigue() {
        let json = json!({"_metadata": {"app": "MiniKick", "version": "2.0.1"}, "commands": []});
        let plan = read_backup(&json.to_string()).unwrap();
        assert_eq!(plan.warnings.len(), 1);
        assert!(plan.warnings[0].contains("2.0.1"));
    }

    #[test]
    fn rechaza_lo_que_no_es_un_respaldo_de_minikick() {
        assert!(matches!(
            read_backup("no es json"),
            Err(ReadError::NotJson(_))
        ));
        assert!(matches!(
            read_backup("[]"),
            Err(ReadError::NotMiniKick(None))
        ));
        assert!(matches!(
            read_backup("{}"),
            Err(ReadError::NotMiniKick(None))
        ));
        let other = json!({"_metadata": {"app": "OtraCosa"}}).to_string();
        match read_backup(&other) {
            Err(ReadError::NotMiniKick(Some(app))) => assert_eq!(app, "OtraCosa"),
            other => panic!("se esperaba NotMiniKick, salió {other:?}"),
        }
    }

    #[test]
    fn lee_un_archivo_y_explica_los_fallos_de_lectura() {
        let dir = std::env::temp_dir().join(format!("syon-import-minikick-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("MiniKick_Backup_prueba.json");
        fs::write(&path, backup().to_string()).unwrap();

        assert_eq!(read_backup_file(&path).unwrap().rewards.len(), 2);
        let missing = read_backup_file(&dir.join("no-existe.json")).unwrap_err();
        assert!(matches!(missing, ReadError::Io { .. }));
        assert!(missing.to_string().contains("no-existe.json"));

        fs::remove_dir_all(&dir).unwrap();
    }
}
