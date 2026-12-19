//! Tareas de mantenimiento del repositorio (`cargo xtask <tarea>`).

mod arch_check;
mod docs_check;
mod json;
mod notices;
mod notify;
mod package;
mod sync_sherpa;
mod tts_bundle;
mod verify;

use std::{env, path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    match env::args().nth(1).as_deref() {
        Some("docs-check") => run_docs_check(),
        Some("arch-check") => run_arch_check(),
        Some("bundle-tts") => run_bundle_tts(),
        Some("verify") => run_verify(),
        Some("package") => run_package(),
        Some("sync-sherpa") => {
            let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
            sync_sherpa::run(&root)
        }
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
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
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
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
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
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dist/tts");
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
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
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
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let args: Vec<String> = env::args().skip(2).collect();
    let jobs = args
        .windows(2)
        .find(|pair| pair[0] == "--jobs")
        .map(|pair| pair[1].as_str());
    let notify = args.iter().any(|arg| arg == "--notify");
    verify::run(&root, jobs, notify)
}

fn run_sweep() -> ExitCode {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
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
