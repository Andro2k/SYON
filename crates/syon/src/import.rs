//! `syon import minikick <archivo> [--only <lista>] [--replace] [--apply]` (diseño 030, D1): importa recompensas,
//! comandos y temporizadores del respaldo de MiniKick. Por defecto solo muestra la vista previa y no escribe nada;
//! con `--apply` aplica. Habla con las funciones de `syon-engine` y con el puerto `RewardStore`, así que se prueba sin
//! consola; `commands::import` lo conecta con las carpetas de SYON.

use crate::{cli::MinikickImport, events::sanitize};
use std::{io::Write, path::Path};
use syon_app::{
    ImportCategory, ImportIssue, ImportIssueKind, ImportOptions, ImportOutcome, ImportPlan,
    LeftOut, LeftOutKind, RewardStore, Tally,
};
use syon_engine::{import_files, preview_files, read_minikick};

/// Ejecuta el comando. Devuelve `false` si no pudo hacer lo pedido; el motivo ya salió por `err`.
pub fn execute(
    command: &MinikickImport,
    settings_file: &Path,
    rewards: &dyn RewardStore,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> bool {
    let plan = match read_minikick(&command.path) {
        Ok(plan) => plan,
        Err(error) => {
            let _ = writeln!(err, "{}", sanitize(&error.to_string()));
            return false;
        }
    };
    let options = options(command);

    if !command.apply {
        let outcome = match preview_files(&plan, options, settings_file, rewards) {
            Ok(outcome) => outcome,
            Err(error) => {
                let _ = writeln!(err, "{}", sanitize(&error.to_string()));
                return false;
            }
        };
        let _ = write_report(&plan, &outcome, "Vista previa (no se escribió nada):", out);
        let _ = writeln!(
            out,
            "\nPara importar de verdad, repite el comando con --apply."
        );
        return true;
    }

    match import_files(&plan, options, settings_file, rewards) {
        Ok(report) => {
            let _ = write_report(&plan, &report.outcome, "Importado:", out);
            if let Some(backup) = &report.backup {
                let _ = writeln!(
                    out,
                    "\nCopia de los ajustes anteriores: {}",
                    sanitize(&backup.display().to_string())
                );
            }
            if report.outcome.changes_settings() || report.outcome.changes_rewards() {
                let _ = writeln!(
                    out,
                    "Si SYON está abierto, ciérralo y vuelve a abrirlo para ver los cambios."
                );
            }
            true
        }
        Err(error) => {
            let _ = writeln!(err, "{}", sanitize(&error.to_string()));
            false
        }
    }
}

fn options(command: &MinikickImport) -> ImportOptions {
    let included = |category| {
        command
            .only
            .as_ref()
            .is_none_or(|only| only.contains(&category))
    };
    ImportOptions {
        rewards: included(ImportCategory::Rewards),
        commands: included(ImportCategory::Commands),
        builtins: included(ImportCategory::Builtins),
        timers: included(ImportCategory::Timers),
        replace: command.replace,
    }
}

fn write_report(
    plan: &ImportPlan,
    outcome: &ImportOutcome,
    title: &str,
    out: &mut dyn Write,
) -> std::io::Result<()> {
    match &plan.source_version {
        Some(version) => writeln!(out, "Respaldo de MiniKick {}", sanitize(version))?,
        None => writeln!(out, "Respaldo de MiniKick")?,
    }
    writeln!(out, "{title}")?;
    for (category, tally) in [
        (ImportCategory::Rewards, outcome.rewards),
        (ImportCategory::Commands, outcome.commands),
        (ImportCategory::Builtins, outcome.builtins),
        (ImportCategory::Timers, outcome.timers),
    ] {
        writeln!(
            out,
            "  {:<20} {}  (el respaldo trae {})",
            category_label(category),
            tally_text(tally),
            plan.count(category)
        )?;
    }

    let missing = plan.missing_media().len();
    if missing > 0 {
        writeln!(
            out,
            "\n{missing} de {} recompensas apuntan a un archivo que no existe en este equipo: se importan igual, \
             pero no sonarán hasta corregir la ruta (`syon rewards edit`).",
            plan.rewards.len()
        )?;
    }
    if !plan.issues.is_empty() {
        writeln!(out, "\nDel respaldo no entran:")?;
        for issue in &plan.issues {
            writeln!(out, "  {}", issue_line(issue))?;
        }
    }
    if !plan.left_out.is_empty() {
        writeln!(out, "\nNo se importa:")?;
        for left in &plan.left_out {
            writeln!(out, "  {}", left_out_line(*left))?;
        }
    }
    let notes: Vec<&String> = plan.warnings.iter().chain(&outcome.notes).collect();
    if !notes.is_empty() {
        writeln!(out, "\nAvisos:")?;
        for note in notes {
            writeln!(out, "  - {}", sanitize(note))?;
        }
    }
    Ok(())
}

fn category_label(category: ImportCategory) -> &'static str {
    match category {
        ImportCategory::Rewards => "Recompensas",
        ImportCategory::Commands => "Comandos",
        ImportCategory::Builtins => "Comandos integrados",
        ImportCategory::Timers => "Temporizadores",
    }
}

fn tally_text(tally: Tally) -> String {
    format!(
        "{} nuevos, {} reemplazados, {} omitidos",
        tally.added, tally.replaced, tally.skipped
    )
}

fn issue_line(issue: &ImportIssue) -> String {
    let reason = match &issue.kind {
        ImportIssueKind::NoEquivalent => "no tiene equivalente en SYON".to_owned(),
        ImportIssueKind::InvalidPattern(detail) => {
            format!("el patrón no sirve en SYON: {}", sanitize(detail))
        }
        ImportIssueKind::Invalid(detail) => sanitize(detail),
        ImportIssueKind::Repeated => "repite a otro del respaldo".to_owned(),
    };
    format!(
        "{} «{}»: {reason}",
        category_label(issue.category),
        sanitize(&issue.item)
    )
}

fn left_out_line(left: LeftOut) -> String {
    let reason = match left.kind {
        LeftOutKind::Settings => "ajustes: cada persona los configura en SYON",
        LeftOutKind::Widgets => "widgets: cada persona los configura en SYON",
        LeftOutKind::Playlists => "listas de reproducción: cada persona las crea en SYON",
        LeftOutKind::Alerts => "alertas de seguimiento: SYON no lleva esos overlays",
        LeftOutKind::SpamFilters => "filtros de spam con castigo: SYON no tiene equivalente",
        LeftOutKind::Schedules => "programación de título y categoría: SYON no tiene equivalente",
        LeftOutKind::Webhooks => {
            "webhooks: sus direcciones van cifradas para la cuenta de Windows que exportó; vuelve a escribirlas con `syon webhooks add`"
        }
    };
    format!("{} {reason}", left.count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::PathBuf};
    use syon_storage_sqlite::SqliteRewardStore;

    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("syon-cli-import-{name}-{}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const BACKUP: &str = r#"{
        "_metadata": {"app": "MiniKick", "version": "v1.6.9"},
        "settings": {"giphy_api_key": "SECRETO-DE-PRUEBA"},
        "rewards": {"kick:Agua": {"platform": "kick", "name": "Agua", "filepath": "/no/existe/agua.mp4"}},
        "commands": [
            {"trigger": "!redes", "response": "Sígueme", "permission": "everyone"},
            {"trigger": "!systts", "response": "[PLUGIN_CHAT_SYSTTS]"}
        ],
        "timers": [{"name": "Agua", "messages": ["Bebe agua"], "interval_online": 15}],
        "widgets": {"a": {}, "b": {}}
    }"#;

    fn run(dir: &Dir, apply: bool, only: Option<Vec<ImportCategory>>) -> (bool, String, String) {
        let file = dir.0.join("respaldo.json");
        fs::write(&file, BACKUP).unwrap();
        let command = MinikickImport {
            path: file,
            apply,
            replace: false,
            only,
        };
        let rewards = SqliteRewardStore::new(dir.0.join("syon.sqlite3"));
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let ok = execute(
            &command,
            &dir.0.join("settings.toml"),
            &rewards,
            &mut out,
            &mut err,
        );
        (
            ok,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn sin_apply_muestra_la_vista_previa_y_no_escribe() {
        let dir = Dir::new("preview");

        let (ok, out, err) = run(&dir, false, None);

        assert!(ok, "{err}");
        assert!(out.contains("Vista previa (no se escribió nada):"));
        assert!(out.contains("Recompensas") && out.contains("1 nuevos"));
        assert!(out.contains("Temporizadores"));
        assert!(out.contains("no tiene equivalente en SYON"));
        assert!(out.contains("2 widgets"));
        assert!(out.contains("no existe en este equipo"));
        assert!(out.contains("--apply"));
        assert!(!out.contains("SECRETO-DE-PRUEBA"));
        assert!(!dir.0.join("settings.toml").exists());
        assert!(!dir.0.join("syon.sqlite3").exists());
    }

    #[test]
    fn con_apply_escribe_y_la_segunda_vez_omite_lo_que_ya_esta() {
        let dir = Dir::new("apply");

        let (ok, out, err) = run(&dir, true, None);
        assert!(ok, "{err}");
        assert!(out.starts_with("Respaldo de MiniKick v1.6.9\nImportado:"));
        assert!(dir.0.join("settings.toml").exists());
        assert!(dir.0.join("syon.sqlite3").exists());

        let (ok, out, err) = run(&dir, true, None);
        assert!(ok, "{err}");
        assert!(out.contains("0 nuevos, 0 reemplazados, 1 omitidos"));
        assert!(
            !out.contains("Copia"),
            "no había nada que copiar ni cambiar"
        );
    }

    #[test]
    fn only_limita_las_categorias() {
        let dir = Dir::new("only");

        let (ok, _, err) = run(&dir, true, Some(vec![ImportCategory::Rewards]));

        assert!(ok, "{err}");
        assert!(dir.0.join("syon.sqlite3").exists());
        assert!(!dir.0.join("settings.toml").exists());
    }

    #[test]
    fn un_archivo_que_no_es_un_respaldo_falla_con_el_motivo() {
        let dir = Dir::new("bad");
        let file = dir.0.join("otro.json");
        fs::write(&file, r#"{"_metadata": {"app": "OtraCosa"}}"#).unwrap();
        let command = MinikickImport {
            path: file,
            apply: true,
            replace: false,
            only: None,
        };
        let rewards = SqliteRewardStore::new(dir.0.join("syon.sqlite3"));
        let (mut out, mut err) = (Vec::new(), Vec::new());

        let ok = execute(
            &command,
            &dir.0.join("settings.toml"),
            &rewards,
            &mut out,
            &mut err,
        );

        assert!(!ok);
        assert!(String::from_utf8(err).unwrap().contains("OtraCosa"));
        assert!(out.is_empty());
    }
}
