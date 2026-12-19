use crate::{arch_check, docs_check, notify};
use std::{
    env,
    path::Path,
    process::{Command, ExitCode},
    time::Instant,
};

/// Ejecuta las comprobaciones del workspace. Con `announce`, avisa con una notificación del sistema al terminar, sea cual
/// sea el resultado; que el aviso falle no cambia el código de salida.
pub fn run(root: &Path, jobs: Option<&str>, announce: bool) -> ExitCode {
    let started = Instant::now();
    let success = run_steps(root, jobs);
    if announce {
        notify::finished(success, started.elapsed());
    }
    if success {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Ejecuta las comprobaciones principales del workspace, en orden y sin ruido de éxito; `true` si todas pasaron.
fn run_steps(root: &Path, jobs: Option<&str>) -> bool {
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let steps = cargo_steps();
    let total = steps.len() + 2;

    for (index, step) in steps.iter().enumerate() {
        println!(
            "verify [{}/{}]: ejecutando {}...",
            index + 1,
            total,
            step.name
        );
        let mut command = Command::new(&cargo);
        command.args(step.args).current_dir(root);
        if let Some(count) = jobs {
            command.env("CARGO_BUILD_JOBS", count);
        }

        let output = match command.output() {
            Ok(output) => output,
            Err(error) => {
                eprintln!(
                    "verify [{}/{}]: no se pudo ejecutar `{}`: {error}",
                    index + 1,
                    total,
                    cargo_command(step)
                );
                return false;
            }
        };

        if !output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            eprintln!(
                "verify [{}/{}]: `{}` falló (código {:?})",
                index + 1,
                total,
                cargo_command(step),
                output.status.code()
            );
            let excerpt = if step.name == "test" {
                test_failure_excerpt(&stdout, &stderr)
            } else {
                let details = format!("{stdout}\n{stderr}");
                failure_excerpt(&details)
            };
            if !excerpt.is_empty() {
                eprintln!("{excerpt}");
            }
            return false;
        }

        println!("verify [{}/{}]: {} correcto", index + 1, total, step.name);
    }

    let docs_index = steps.len() + 1;
    let doc_problems = docs_check::check(root);
    if !doc_problems.is_empty() {
        eprintln!("verify [{docs_index}/{total}]: docs-check encontró problemas");
        for problem in doc_problems {
            eprintln!("  {problem}");
        }
        return false;
    }
    println!("verify [{docs_index}/{total}]: docs-check correcto");

    let arch_index = steps.len() + 2;
    let members = match arch_check::load_members(root) {
        Ok(members) => members,
        Err(error) => {
            eprintln!("verify [{arch_index}/{total}]: arch-check falló: {error}");
            return false;
        }
    };
    let arch_problems = arch_check::check(&members);
    if !arch_problems.is_empty() {
        eprintln!("verify [{arch_index}/{total}]: arch-check encontró problemas");
        for problem in arch_problems {
            eprintln!("  {problem}");
        }
        return false;
    }
    println!("verify [{arch_index}/{total}]: arch-check correcto");
    true
}

/// Comandos Cargo que deben completarse antes de los chequeos documentales y arquitectónicos.
fn cargo_steps() -> [CargoStep; 3] {
    [
        CargoStep {
            name: "fmt",
            args: &["fmt", "--all", "--check"],
        },
        CargoStep {
            name: "clippy",
            args: &[
                "clippy",
                "--workspace",
                "--all-targets",
                "--locked",
                "--",
                "-D",
                "warnings",
            ],
        },
        CargoStep {
            name: "test",
            args: &["test", "--workspace", "--locked"],
        },
    ]
}

/// Devuelve el comando que se mostrará si falla un paso de Cargo.
fn cargo_command(step: &CargoStep) -> String {
    format!("cargo {}", step.args.join(" "))
}

/// Un paso de Cargo en el orden de verificación.
struct CargoStep {
    name: &'static str,
    args: &'static [&'static str],
}

/// Devuelve como máximo las últimas ocho líneas del diagnóstico de un comando fallido.
fn failure_excerpt(output: &str) -> String {
    let mut lines: Vec<&str> = output.trim_end().lines().rev().take(8).collect();
    lines.reverse();
    lines.join("\n")
}

/// En `cargo test`, omite líneas `... ok` de `stdout` y añade el cierre de `stderr`.
fn test_failure_excerpt(stdout: &str, stderr: &str) -> String {
    let stdout_lines: Vec<&str> = stdout
        .trim_end()
        .lines()
        .filter(|line| !(line.starts_with("test ") && line.ends_with("... ok")))
        .collect();
    let start = stdout_lines.len().saturating_sub(80);
    let stdout_tail = stdout_lines[start..].join("\n");
    let stderr_tail = failure_excerpt(stderr);
    match (stdout_tail.is_empty(), stderr_tail.is_empty()) {
        (true, true) => String::new(),
        (false, true) => stdout_tail,
        (true, false) => stderr_tail,
        (false, false) => format!("{stdout_tail}\n{stderr_tail}"),
    }
}

#[cfg(test)]
mod tests {
    use super::{cargo_command, cargo_steps, failure_excerpt, test_failure_excerpt};

    #[test]
    fn cargo_checks_keep_the_required_order_and_arguments() {
        let steps = cargo_steps();
        let actual: Vec<(&str, Vec<&str>)> = steps
            .iter()
            .map(|step| (step.name, step.args.to_vec()))
            .collect();

        assert_eq!(
            actual,
            [
                ("fmt", vec!["fmt", "--all", "--check"]),
                (
                    "clippy",
                    vec![
                        "clippy",
                        "--workspace",
                        "--all-targets",
                        "--locked",
                        "--",
                        "-D",
                        "warnings"
                    ]
                ),
                ("test", vec!["test", "--workspace", "--locked"]),
            ]
        );
    }

    #[test]
    fn failure_excerpt_keeps_only_the_last_eight_lines() {
        let output = (1..=12)
            .map(|line| format!("línea {line}"))
            .collect::<Vec<_>>()
            .join("\n");

        assert_eq!(
            failure_excerpt(&output),
            (5..=12)
                .map(|line| format!("línea {line}"))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }

    #[test]
    fn test_failure_excerpt_keeps_stdout_failures_and_stderr_tail() {
        let stdout = "test a ... ok\nfailures:\npanicked\ntest result: FAILED.";
        let stderr = "Running unittests\nerror: test failed";

        assert_eq!(
            test_failure_excerpt(stdout, stderr),
            "failures:\npanicked\ntest result: FAILED.\nRunning unittests\nerror: test failed"
        );
    }

    #[test]
    fn command_description_contains_the_full_cargo_command() {
        let clippy = &cargo_steps()[1];

        assert_eq!(
            cargo_command(clippy),
            "cargo clippy --workspace --all-targets --locked -- -D warnings"
        );
    }
}
