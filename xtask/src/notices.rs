//! Avisos de licencias de terceros que acompañan al instalador (ADR-0031), sacados de `cargo metadata`.

use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fmt::Write,
    fs,
    path::Path,
    process::Command,
};

/// Plataforma que se distribuye: las dependencias de otras no van en el instalador.
const TARGET: &str = "x86_64-pc-windows-msvc";
/// Licencia del solver que va incrustado en `syon-music-youtube` (ADR-0046).
const VENDORED_SOLVER: &str = "crates/syon-music-youtube/assets/ejs/LICENSE";
/// Comienzo de los nombres de los archivos que acompañan a una licencia.
const LICENSE_FILES: [&str; 3] = ["license", "copying", "notice"];

const HEADER: &str = "SYON incluye software de terceros. Para cada paquete se indican su versión, la licencia que declara,\n\
dónde está su código fuente y los textos que trae. SYON también distribuye sherpa-onnx (Apache-2.0,\n\
https://github.com/k2-fsa/sherpa-onnx) y ONNX Runtime (MIT, https://github.com/microsoft/onnxruntime).\n";

/// Texto con los paquetes externos de los que depende el binario `syon` al ejecutarse.
pub fn generate(root: &Path) -> Result<String, String> {
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--locked"])
        .args(["--filter-platform", TARGET])
        .current_dir(root)
        .output()
        .map_err(|e| format!("no se pudo ejecutar cargo metadata: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "cargo metadata falló: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let metadata = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("cargo metadata no devolvió JSON: {e}"))?;
    let mut text = notices(&metadata)?;
    let solver = root.join(VENDORED_SOLVER);
    let license = fs::read_to_string(&solver)
        .map_err(|e| format!("no se pudo leer {}: {e}", solver.display()))?;
    let _ = write!(
        text,
        "\n{}\nyt-dlp/ejs (copiado en el repositorio)\n\n{}\n",
        "=".repeat(78),
        license.trim_end()
    );
    Ok(text)
}

fn notices(metadata: &Value) -> Result<String, String> {
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
    let packages: BTreeMap<String, Value> = list(&metadata["packages"])
        .into_iter()
        .filter_map(|p| Some((p["id"].as_str()?.to_owned(), p)))
        .collect();
    let nodes: BTreeMap<String, Value> = list(&metadata["resolve"]["nodes"])
        .into_iter()
        .filter_map(|n| Some((n["id"].as_str()?.to_owned(), n)))
        .collect();
    let binary = packages
        .iter()
        .find(|(_, p)| p["name"] == "syon" && p["source"].is_null())
        .map(|(id, _)| id.clone())
        .ok_or("cargo metadata no trae el paquete syon")?;

    // Solo las dependencias normales: las de desarrollo y compilación no se distribuyen.
    let mut seen = BTreeSet::new();
    let mut pending = vec![binary];
    while let Some(id) = pending.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        let Some(node) = nodes.get(&id) else { continue };
        for dep in list(&node["deps"]) {
            let normal = list(&dep["dep_kinds"]).iter().any(|k| k["kind"].is_null());
            if let (true, Some(id)) = (normal, dep["pkg"].as_str()) {
                pending.push(id.to_owned());
            }
        }
    }

    let mut external: Vec<&Value> = seen
        .iter()
        .filter_map(|id| packages.get(id))
        .filter(|p| !p["source"].is_null())
        .collect();
    external.sort_by_key(|p| (p["name"].as_str(), p["version"].as_str()));

    let mut text = HEADER.to_owned();
    for package in external {
        let field = |key: &str| package[key].as_str().unwrap_or("sin declarar");
        let _ = write!(
            text,
            "\n{}\n{} {}\nLicencia: {}\nCódigo: {}\n",
            "=".repeat(78),
            field("name"),
            field("version"),
            field("license"),
            field("repository"),
        );
        if let Some(dir) = package["manifest_path"]
            .as_str()
            .and_then(|path| Path::new(path).parent())
        {
            append_license_files(dir, &mut text)?;
        }
    }
    Ok(text)
}

fn append_license_files(dir: &Path, text: &mut String) -> Result<(), String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(());
    };
    let mut files: Vec<_> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase();
            path.is_file() && LICENSE_FILES.iter().any(|start| name.starts_with(start))
        })
        .collect();
    files.sort();
    for file in files {
        let bytes =
            fs::read(&file).map_err(|e| format!("no se pudo leer {}: {e}", file.display()))?;
        let _ = write!(text, "\n{}\n", String::from_utf8_lossy(&bytes).trim_end());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct TempDir(std::path::PathBuf);

    impl std::ops::Deref for TempDir {
        type Target = Path;

        fn deref(&self) -> &Self::Target {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn solo_lista_las_dependencias_externas_que_se_ejecutan() {
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let count = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir =
            TempDir(env::temp_dir().join(format!("syon-notices-{}-{count}", std::process::id())));
        let _ = fs::remove_dir_all(&*dir);
        fs::create_dir_all(&*dir).unwrap();
        fs::write(dir.join("LICENSE-MIT"), "texto de la licencia").unwrap();
        let package = |id: &str, source: Value| {
            json!({"id": id, "name": id, "version": "1.0.0", "license": "MIT", "source": source,
                   "manifest_path": dir.join("Cargo.toml")})
        };
        let dep = |id: &str, kind: Value| json!({"pkg": id, "dep_kinds": [{"kind": kind}]});
        let metadata = json!({
            "packages": [package("syon", Value::Null), package("usada", json!("registry")),
                         package("de-pruebas", json!("registry"))],
            "resolve": {"nodes": [{"id": "syon",
                "deps": [dep("usada", Value::Null), dep("de-pruebas", json!("dev"))]}]},
        });

        let text = notices(&metadata).unwrap();

        assert!(text.contains("usada 1.0.0") && text.contains("texto de la licencia"));
        assert!(!text.contains("de-pruebas") && !text.contains("\nsyon 1.0.0"));
    }
}
