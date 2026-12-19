//! Tareas de mantenimiento del repositorio (`cargo xtask <tarea>`).

mod arch_check;
mod docs_check;
mod notices;
mod notify;
mod package;
mod sync_sherpa;
mod tts_bundle;
mod verify;

use std::{env, path::PathBuf, process::ExitCode};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn main() -> ExitCode {
    match env::args().nth(1).as_deref() {
        Some("docs-check") => run_docs_check(),
        Some("arch-check") => run_arch_check(),
        Some("bundle-tts") => run_bundle_tts(),
        Some("verify") => run_verify(),
        Some("package") => run_package(),
        Some("sync-sherpa") => sync_sherpa::run(&workspace_root()),
        Some("sweep") => run_sweep(),
        _ => {
            eprintln!(
                "uso: cargo xtask <docs-check|arch-check|bundle-tts|package|verify|sync-sherpa|sweep>"
            );
            ExitCode::from(2)
        }
    }
}

fn run_docs_check() -> ExitCode {
    let root = workspace_root();
    let problems = docs_check::check(&root);
    if problems.is_empty() {
        println!("docs-check: sin problemas");
        ExitCode::SUCCESS
    } else {
        for problem in &problems {
            eprintln!("docs-check: {problem}");
        }
        ExitCode::FAILURE
    }
}

fn run_arch_check() -> ExitCode {
    let root = workspace_root();
    let members = match arch_check::load_members(&root) {
        Ok(members) => members,
        Err(error) => {
            eprintln!("arch-check: {error}");
            return ExitCode::FAILURE;
        }
    };
    let problems = arch_check::check(&members);
    if problems.is_empty() {
        println!("arch-check: sin problemas ({} crates)", members.len());
        ExitCode::SUCCESS
    } else {
        for problem in &problems {
            eprintln!("arch-check: {problem}");
        }
        ExitCode::FAILURE
    }
}

fn run_bundle_tts() -> ExitCode {
    let root = workspace_root().join("dist/tts");
    let manifest = root.join("manifest.json");
    match tts_bundle::verify_bundle(&root, &manifest) {
        Ok(()) => {
            println!("bundle-tts: paquete TTS válido");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("bundle-tts: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run_package() -> ExitCode {
    let root = workspace_root();
    match package::run(&root) {
        Ok(output) => {
            println!("package: instalador en {}", output.display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("package: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run_verify() -> ExitCode {
    let root = workspace_root();
    let (jobs, notify) = match parse_verify_args(env::args().skip(2)) {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("verify: {error}");
            eprintln!("uso: cargo xtask verify [--jobs <n>] [--notify]");
            return ExitCode::from(2);
        }
    };
    verify::run(&root, jobs.as_deref(), notify)
}

fn parse_verify_args(
    args: impl IntoIterator<Item = String>,
) -> Result<(Option<String>, bool), String> {
    let mut args = args.into_iter();
    let mut jobs = None;
    let mut notify = false;
    while let Some(arg) = args.next() {
        if arg == "--notify" {
            notify = true;
        } else if arg == "--jobs" {
            let value = args
                .next()
                .filter(|v| !v.is_empty() && !v.starts_with('-'))
                .ok_or("falta el valor tras --jobs")?;
            jobs = Some(value);
        } else if let Some(value) = arg.strip_prefix("--jobs=") {
            if value.is_empty() || value.starts_with('-') {
                return Err("falta el valor tras --jobs=".to_owned());
            }
            jobs = Some(value.to_owned());
        } else {
            return Err(format!("opción desconocida: {arg}"));
        }
    }
    Ok((jobs, notify))
}

fn run_sweep() -> ExitCode {
    let root = workspace_root();
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    match std::process::Command::new(cargo)
        .args(["sweep", "--time", "3"])
        .current_dir(root)
        .status()
    {
        Ok(status) if status.success() => ExitCode::SUCCESS,
        Ok(_) => {
            eprintln!("sweep: falló (¿está instalado `cargo-sweep`?)");
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("sweep: no se pudo ejecutar cargo: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::parse_verify_args;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn parse_verify_args_acepta_jobs_y_notify() {
        assert_eq!(parse_verify_args(args(&[])), Ok((None, false)));
        assert_eq!(
            parse_verify_args(args(&["--jobs", "4", "--notify"])),
            Ok((Some("4".to_owned()), true))
        );
        assert_eq!(
            parse_verify_args(args(&["--jobs=2"])),
            Ok((Some("2".to_owned()), false))
        );
    }

    #[test]
    fn parse_verify_args_rechaza_banderas_invalidas_o_incompletas() {
        assert!(parse_verify_args(args(&["--jobs"])).is_err());
        assert!(parse_verify_args(args(&["--jobs", "--notify"])).is_err());
        assert!(parse_verify_args(args(&["--jobs="])).is_err());
        assert!(parse_verify_args(args(&["--desconocida"])).is_err());
    }
}
