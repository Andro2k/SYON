//! `cargo xtask sync-sherpa`: sincroniza la versión y los SHA-256 de `sherpa-onnx`
//! desde `Cargo.toml` hacia `.github/workflows/ci.yml`, `.github/workflows/release.yml`,
//! `xtask/src/tts_bundle.rs` y `docs/tts-package-manifest.example.json`.

use crate::tts_bundle::sha256_file;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

const LINUX_PLATFORM: &str = "linux-x64-shared-lib";
const WIN_PLATFORM: &str = "win-x64-shared-MT-Release-lib";

pub fn run(root: &Path) -> ExitCode {
    match sync(root) {
        Ok(version) => {
            println!(
                "sync-sherpa: ci.yml, release.yml, tts_bundle.rs y tts-package-manifest.example.json actualizados a v{version}"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("sync-sherpa: {error}");
            ExitCode::FAILURE
        }
    }
}

fn sync(root: &Path) -> Result<String, String> {
    let cargo_toml = fs::read_to_string(root.join("Cargo.toml"))
        .map_err(|e| format!("no se pudo leer Cargo.toml: {e}"))?;
    let version = extract_sherpa_version(&cargo_toml)?;

    println!("sync-sherpa: calculando hashes para sherpa-onnx v{version}...");
    let linux_sha = fetch_and_hash(&version, LINUX_PLATFORM)?;
    let win_sha = fetch_and_hash(&version, WIN_PLATFORM)?;

    let ci_path = root.join(".github/workflows/ci.yml");
    let release_path = root.join(".github/workflows/release.yml");
    let bundle_path = root.join("xtask/src/tts_bundle.rs");
    let example_path = root.join("docs/tts-package-manifest.example.json");

    let ci_raw =
        fs::read_to_string(&ci_path).map_err(|e| format!("no se pudo leer ci.yml: {e}"))?;
    let release_raw = fs::read_to_string(&release_path)
        .map_err(|e| format!("no se pudo leer release.yml: {e}"))?;
    let bundle_raw = fs::read_to_string(&bundle_path)
        .map_err(|e| format!("no se pudo leer tts_bundle.rs: {e}"))?;
    let example_raw = fs::read_to_string(&example_path)
        .map_err(|e| format!("no se pudo leer tts-package-manifest.example.json: {e}"))?;

    let ci_updated = update_ci_yml(&ci_raw, &version, &linux_sha, &win_sha)?;
    let release_updated = update_release_yml(&release_raw, &version, &win_sha)?;
    let bundle_updated = update_tts_bundle(&bundle_raw, &version)?;
    let example_updated = update_example_manifest(&example_raw, &version)?;

    fs::write(&ci_path, ci_updated).map_err(|e| format!("no se pudo escribir ci.yml: {e}"))?;
    fs::write(&release_path, release_updated)
        .map_err(|e| format!("no se pudo escribir release.yml: {e}"))?;
    fs::write(&bundle_path, bundle_updated)
        .map_err(|e| format!("no se pudo escribir tts_bundle.rs: {e}"))?;
    fs::write(&example_path, example_updated)
        .map_err(|e| format!("no se pudo escribir tts-package-manifest.example.json: {e}"))?;

    Ok(version)
}

fn fetch_and_hash(version: &str, platform: &str) -> Result<String, String> {
    let file_name = format!("sherpa-onnx-v{version}-{platform}.tar.bz2");
    let url =
        format!("https://github.com/k2-fsa/sherpa-onnx/releases/download/v{version}/{file_name}");
    let temp_path: PathBuf = env::temp_dir().join(&file_name);

    let status = Command::new("curl")
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--output",
        ])
        .arg(&temp_path)
        .arg(&url)
        .status()
        .map_err(|e| format!("no se pudo ejecutar curl: {e}"))?;

    if !status.success() {
        let _ = fs::remove_file(&temp_path);
        return Err(format!("falló la descarga de {url}"));
    }

    let hash = sha256_file(&temp_path).map_err(|e| format!("no se pudo leer {file_name}: {e}"));
    let _ = fs::remove_file(&temp_path);
    hash
}

fn extract_sherpa_version(cargo_toml: &str) -> Result<String, String> {
    for line in cargo_toml.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("sherpa-onnx") && trimmed.contains("version") {
            let after_eq = trimmed
                .split("version")
                .nth(1)
                .and_then(|s| s.split('"').nth(1))
                .ok_or("formato de versión inválido en Cargo.toml")?;
            let clean = after_eq.trim_start_matches('=').trim();
            if !clean.is_empty() {
                return Ok(clean.to_owned());
            }
        }
    }
    Err("no se encontró `sherpa-onnx` en Cargo.toml".to_owned())
}

fn update_ci_yml(
    content: &str,
    version: &str,
    linux_sha: &str,
    win_sha: &str,
) -> Result<String, String> {
    let mut out = Vec::new();
    let mut current_platform: Option<&str> = None;
    let mut updated_version = false;
    let mut updated_linux = false;
    let mut updated_win = false;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("SHERPA_ONNX_VERSION:") {
            let indent = &line[..line.len() - trimmed.len()];
            out.push(format!("{indent}SHERPA_ONNX_VERSION: \"{version}\""));
            updated_version = true;
            continue;
        }
        if trimmed.starts_with("sherpa_platform:") {
            current_platform = trimmed.split(':').nth(1).map(str::trim);
        }
        if trimmed.starts_with("sherpa_sha256:") {
            let indent = &line[..line.len() - trimmed.len()];
            match current_platform {
                Some(LINUX_PLATFORM) => {
                    out.push(format!("{indent}sherpa_sha256: {linux_sha}"));
                    updated_linux = true;
                    continue;
                }
                Some(WIN_PLATFORM) => {
                    out.push(format!("{indent}sherpa_sha256: {win_sha}"));
                    updated_win = true;
                    continue;
                }
                _ => {}
            }
        }
        out.push(line.to_owned());
    }

    if !(updated_version && updated_linux && updated_win) {
        return Err("no se encontraron todos los campos esperados en ci.yml".to_owned());
    }

    Ok(join_lines(out, content.ends_with('\n')))
}

fn update_release_yml(content: &str, version: &str, win_sha: &str) -> Result<String, String> {
    let mut out = Vec::new();
    let mut updated_version = false;
    let mut updated_sha = false;

    for line in content.lines() {
        let trimmed = line.trim_start();
        let indent = &line[..line.len() - trimmed.len()];
        if trimmed.starts_with("SHERPA_ONNX_VERSION:") {
            out.push(format!("{indent}SHERPA_ONNX_VERSION: \"{version}\""));
            updated_version = true;
        } else if trimmed.starts_with("SHERPA_SHA256:") {
            out.push(format!("{indent}SHERPA_SHA256: {win_sha}"));
            updated_sha = true;
        } else {
            out.push(line.to_owned());
        }
    }

    if !(updated_version && updated_sha) {
        return Err("no se encontraron todos los campos esperados en release.yml".to_owned());
    }

    Ok(join_lines(out, content.ends_with('\n')))
}

fn update_tts_bundle(content: &str, version: &str) -> Result<String, String> {
    let mut out = Vec::new();
    let mut updated = false;

    for line in content.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("const SHERPA_ONNX: &str =") {
            let indent = &line[..line.len() - trimmed.len()];
            out.push(format!("{indent}const SHERPA_ONNX: &str = \"{version}\";"));
            updated = true;
        } else {
            out.push(line.to_owned());
        }
    }

    if !updated {
        return Err("no se encontró `const SHERPA_ONNX` en tts_bundle.rs".to_owned());
    }

    Ok(join_lines(out, content.ends_with('\n')))
}

fn update_example_manifest(content: &str, version: &str) -> Result<String, String> {
    let mut out = Vec::new();
    let mut updated = false;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("\"sherpa_onnx\":") {
            let indent = &line[..line.len() - trimmed.len()];
            let comma = if trimmed.ends_with(',') { "," } else { "" };
            out.push(format!("{indent}\"sherpa_onnx\": \"{version}\"{comma}"));
            updated = true;
        } else {
            out.push(line.to_owned());
        }
    }

    if !updated {
        return Err(
            "no se encontró `\"sherpa_onnx\"` en tts-package-manifest.example.json".to_owned(),
        );
    }

    Ok(join_lines(out, content.ends_with('\n')))
}

fn join_lines(lines: Vec<String>, trailing_newline: bool) -> String {
    let mut result = lines.join("\n");
    if trailing_newline {
        result.push('\n');
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extrae_version_exacta_desde_cargo_toml() {
        let toml = r#"sherpa-onnx = { version = "=2.0.4", default-features = false }"#;
        assert_eq!(extract_sherpa_version(toml).unwrap(), "2.0.4");
    }

    #[test]
    fn actualiza_ci_tts_bundle_y_manifiesto_en_una_pasada() {
        let ci = "env:\n  SHERPA_ONNX_VERSION: \"2.0.3\"\n  - os: ubuntu-latest\n    sherpa_platform: linux-x64-shared-lib\n    sherpa_sha256: aaa\n  - os: windows-latest\n    sherpa_platform: win-x64-shared-MT-Release-lib\n    sherpa_sha256: bbb\n";
        let updated_ci = update_ci_yml(ci, "2.0.4", "111", "222").unwrap();
        assert!(updated_ci.contains("SHERPA_ONNX_VERSION: \"2.0.4\""));
        assert!(updated_ci.contains("sherpa_sha256: 111"));
        assert!(updated_ci.contains("sherpa_sha256: 222"));

        let release = "env:\n  SHERPA_ONNX_VERSION: \"2.0.3\"\n  SHERPA_SHA256: bbb\n";
        let updated_release = update_release_yml(release, "2.0.4", "222").unwrap();
        assert!(updated_release.contains("  SHERPA_ONNX_VERSION: \"2.0.4\""));
        assert!(updated_release.contains("  SHERPA_SHA256: 222"));

        let bundle = "const PACKAGE: &str = \"x\";\nconst SHERPA_ONNX: &str = \"2.0.3\";\n";
        let updated_bundle = update_tts_bundle(bundle, "2.0.4").unwrap();
        assert!(updated_bundle.contains("const SHERPA_ONNX: &str = \"2.0.4\";"));

        let manifest = "{\n  \"package\": \"syon-supertonic-spanish\",\n  \"sherpa_onnx\": \"2.0.3\",\n  \"files\": []\n}\n";
        let updated_manifest = update_example_manifest(manifest, "2.0.4").unwrap();
        assert!(updated_manifest.contains("  \"sherpa_onnx\": \"2.0.4\","));
    }
}
