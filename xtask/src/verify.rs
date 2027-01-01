use crate::{arch_check, docs_check, notify};
use std::{
    env,
    path::Path,
    process::{Command, ExitCode},
    time::{Duration, Instant},
};

/// Versión de cargo-nextest que usa la CI (`.github/workflows/ci.yml`).
const NEXTEST: &str = "0.9.154";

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
    let total_started = Instant::now();
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let steps = cargo_steps();
    let total = steps.len() + 2;

    for (index, step) in steps.iter().enumerate() {
        let step_started = Instant::now();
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
                    "verify [{}/{}]: no se pudo ejecutar `{}` ({}): {error}",
                    index + 1,
                    total,
                    cargo_command(step),
                    format_duration(step_started.elapsed())
                );
                return false;
            }
        };

        let elapsed = format_duration(step_started.elapsed());
        if !output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            eprintln!(
                "verify [{}/{}]: `{}` falló en {elapsed} (código {:?})",
                index + 1,
                total,
                cargo_command(step),
                output.status.code()
            );
            if stderr.contains("no such command") && step.name == "test" {
                eprintln!(
                    "falta cargo-nextest: cargo install cargo-nextest --version {NEXTEST} --locked"
                );
            }
            let excerpt = if matches!(step.name, "test" | "doctest") {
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

        println!(
            "verify [{}/{}]: {} correcto ({elapsed})",
            index + 1,
            total,
            step.name
        );
    }

    let docs_index = steps.len() + 1;
    let docs_started = Instant::now();
    let doc_problems = docs_check::check(root);
    let docs_elapsed = format_duration(docs_started.elapsed());
    if !doc_problems.is_empty() {
        eprintln!("verify [{docs_index}/{total}]: docs-check encontró problemas ({docs_elapsed})");
        for problem in doc_problems {
            eprintln!("  {problem}");
        }
        return false;
    }
    println!("verify [{docs_index}/{total}]: docs-check correcto ({docs_elapsed})");

    let arch_index = steps.len() + 2;
    let arch_started = Instant::now();
    let members = match arch_check::load_members(root) {
        Ok(members) => members,
        Err(error) => {
            eprintln!(
                "verify [{arch_index}/{total}]: arch-check falló ({}): {error}",
                format_duration(arch_started.elapsed())
            );
            return false;
        }
    };
    let arch_problems = arch_check::check(&members);
    let arch_elapsed = format_duration(arch_started.elapsed());
    if !arch_problems.is_empty() {
        eprintln!("verify [{arch_index}/{total}]: arch-check encontró problemas ({arch_elapsed})");
        for problem in arch_problems {
            eprintln!("  {problem}");
        }
        return false;
    }
    println!("verify [{arch_index}/{total}]: arch-check correcto ({arch_elapsed})");
    println!(
        "verify: completado en {}",
        format_duration(total_started.elapsed())
    );
    true
}

/// Formatea una duración de forma legible (`240 ms`, `4.2 s`, `1 min 12 s`).
fn format_duration(elapsed: Duration) -> String {
    if elapsed.as_secs() >= 60 {
        let secs = elapsed.as_secs();
        format!("{} min {} s", secs / 60, secs % 60)
    } else if elapsed.as_secs() >= 1 {
        format!("{:.1} s", elapsed.as_secs_f64())
    } else {
        format!("{} ms", elapsed.as_millis())
    }
}

/// Comandos Cargo que deben completarse antes de los chequeos documentales y arquitectónicos.
fn cargo_steps() -> [CargoStep; 4] {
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
            // nextest corta la prueba que se cuelga y dice cuál es (límite en `.config/nextest.toml`).
            args: &["nextest", "run", "--workspace", "--locked"],
        },
        CargoStep {
            name: "doctest",
            // nextest no ejecuta los ejemplos de la documentación.
            args: &["test", "--workspace", "--doc", "--locked"],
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

/// En las pruebas, omite las que pasaron (`... ok` en `stdout` y `PASS` de nextest en `stderr`) y deja el
/// final de cada salida, donde están los fallos y las pruebas cortadas por tiempo.
fn test_failure_excerpt(stdout: &str, stderr: &str) -> String {
    let stdout_lines: Vec<&str> = stdout
        .trim_end()
        .lines()
        .filter(|line| !(line.starts_with("test ") && line.ends_with("... ok")))
        .collect();
    let start = stdout_lines.len().saturating_sub(80);
    let stdout_tail = stdout_lines[start..].join("\n");
    let stderr_lines: Vec<&str> = stderr
        .trim_end()
        .lines()
        .filter(|line| !line.trim_start().starts_with("PASS "))
        .collect();
    let start = stderr_lines.len().saturating_sub(80);
    let stderr_tail = stderr_lines[start..].join("\n");
    match (stdout_tail.is_empty(), stderr_tail.is_empty()) {
        (true, true) => String::new(),
        (false, true) => stdout_tail,
        (true, false) => stderr_tail,
        (false, false) => format!("{stdout_tail}\n{stderr_tail}"),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        cargo_command, cargo_steps, failure_excerpt, format_duration, test_failure_excerpt,
    };
    use std::time::Duration;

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
                ("test", vec!["nextest", "run", "--workspace", "--locked"]),
                ("doctest", vec!["test", "--workspace", "--doc", "--locked"]),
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
    fn test_failure_excerpt_omits_passed_nextest_tests() {
        let stderr = "    PASS [ 0.1s] a\n TIMEOUT [120.0s] b\nerror: test run failed";

        assert_eq!(
            test_failure_excerpt("", stderr),
            " TIMEOUT [120.0s] b\nerror: test run failed"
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

    #[test]
    fn format_duration_uses_ms_seconds_and_minutes() {
        assert_eq!(format_duration(Duration::from_millis(240)), "240 ms");
        assert_eq!(format_duration(Duration::from_millis(4200)), "4.2 s");
        assert_eq!(format_duration(Duration::from_secs(72)), "1 min 12 s");
    }
}
