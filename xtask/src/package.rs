//! `cargo xtask package`: prepara los archivos, llama a Inno Setup y escribe `SHA256SUMS` (diseño 020).
//! No compila SYON: antes hay que ejecutar `cargo build --release -p syon --locked`.

use std::{
    env,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

/// Archivo de avisos de terceros que se instala junto a la licencia.
const NOTICES: &str = "LICENCIAS-DE-TERCEROS.txt";
/// Manifiesto del modelo de voz: la única fuente de sus nombres y huellas.
const MANIFEST: &str = "docs/tts-package-manifest.example.json";
/// Donde Inno Setup 6 deja su compilador; la variable `ISCC` lo sustituye.
const DEFAULT_ISCC: &str = r"C:\Program Files (x86)\Inno Setup 6\ISCC.exe";
/// Bibliotecas sin las que la voz no arranca.
const REQUIRED_DLLS: [&str; 2] = ["sherpa-onnx-c-api.dll", "onnxruntime.dll"];
/// Release del que el instalador baja el modelo.
const MODEL_RELEASES: &str = "https://github.com/Andro2k/SYON/releases/download/modelo-voz-";

#[derive(serde::Deserialize)]
struct Manifest {
    model: String,
    files: Vec<ModelFile>,
}

#[derive(serde::Deserialize)]
struct ModelFile {
    path: String,
    sha256: String,
}

/// Construye el instalador en `<target>/dist` y devuelve su carpeta.
pub fn run(root: &Path) -> Result<PathBuf, String> {
    let target = env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from);
    let dist = target.join("dist");
    let stage = dist.join("stage");
    let output = dist.join("installer");
    for dir in [&stage, &output] {
        if dir.exists() {
            fs::remove_dir_all(dir)
                .map_err(|e| format!("no se pudo vaciar {}: {e}", dir.display()))?;
        }
        fs::create_dir_all(dir).map_err(|e| format!("no se pudo crear {}: {e}", dir.display()))?;
    }

    let sherpa = env::var_os("SHERPA_ONNX_LIB_DIR")
        .map(PathBuf::from)
        .ok_or("falta SHERPA_ONNX_LIB_DIR, la carpeta con las DLL de sherpa-onnx")?;
    let redist = env::var_os("VC_REDIST").map(PathBuf::from);
    if redist.is_none() {
        eprintln!("package: sin VC_REDIST, el instalador no lleva el runtime de Visual C++");
    }
    stage_files(
        root,
        &target.join("release"),
        &sherpa,
        redist.as_deref(),
        &stage,
    )?;

    let third_party = stage.join(NOTICES);
    fs::write(&third_party, crate::notices::generate(root)?)
        .map_err(|e| format!("no se pudo escribir {}: {e}", third_party.display()))?;

    let manifest = read_manifest(&root.join(MANIFEST))?;
    let script = dist.join("modelo.iss");
    fs::write(&script, model_script(&manifest)?)
        .map_err(|e| format!("no se pudo escribir {}: {e}", script.display()))?;

    let iscc = env::var_os("ISCC").map_or_else(
        || {
            let default = PathBuf::from(DEFAULT_ISCC);
            if default.is_file() {
                default
            } else {
                PathBuf::from("ISCC")
            }
        },
        PathBuf::from,
    );
    let status = Command::new(&iscc)
        .arg(format!("/DAppVersion={}", env!("CARGO_PKG_VERSION")))
        .arg(format!("/DRepoDir={}", root.display()))
        .arg(format!("/DStageDir={}", stage.display()))
        .arg(format!("/DOutputDir={}", output.display()))
        .arg(format!("/DModelScript={}", script.display()))
        .arg(format!("/DModelName={}", manifest.model))
        .arg(format!("/DModelUrl={MODEL_RELEASES}{}", manifest.model))
        .arg(root.join("packaging").join("windows").join("syon.iss"))
        .status()
        .map_err(|e| format!("no se pudo ejecutar {}: {e}", iscc.display()))?;
    if !status.success() {
        return Err("Inno Setup falló".to_owned());
    }
    write_checksums(&output)?;
    Ok(output)
}

/// Copia lo que se instala: el ejecutable, las DLL y las licencias.
fn stage_files(
    root: &Path,
    release: &Path,
    sherpa: &Path,
    redist: Option<&Path>,
    stage: &Path,
) -> Result<(), String> {
    copy(&release.join("syon.exe"), &stage.join("syon.exe"))?;
    copy(&root.join("LICENSE"), &stage.join("LICENSE.txt"))?;
    for name in REQUIRED_DLLS {
        if !sherpa.join(name).is_file() {
            return Err(format!("falta {name} en {}", sherpa.display()));
        }
    }
    for dir in std::iter::once(sherpa).chain(redist) {
        for path in files_in(dir)? {
            if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("dll"))
                && let Some(name) = path.file_name()
            {
                copy(&path, &stage.join(name))?;
            }
        }
    }
    Ok(())
}

fn read_manifest(path: &Path) -> Result<Manifest, String> {
    let raw =
        fs::read(path).map_err(|e| format!("no se pudo leer el manifiesto del modelo: {e}"))?;
    serde_json::from_slice(&raw).map_err(|e| format!("el manifiesto del modelo no es válido: {e}"))
}

/// Procedimiento de Pascal que `syon.iss` incluye: una llamada por archivo del modelo.
fn model_script(manifest: &Manifest) -> Result<String, String> {
    let mut script = "procedure ListModelFiles;\r\nbegin\r\n".to_owned();
    for file in &manifest.files {
        let safe_name = !file.path.is_empty()
            && file
                .path
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
        let safe_hash =
            file.sha256.len() == 64 && file.sha256.bytes().all(|b| b.is_ascii_hexdigit());
        if !safe_name || !safe_hash {
            return Err(format!("entrada no válida en el manifiesto: {}", file.path));
        }
        let _ = write!(
            script,
            "  AddModelFile('{}', '{}');\r\n",
            file.path, file.sha256
        );
    }
    script.push_str("end;\r\n");
    Ok(script)
}

/// Una línea `<sha256>  <nombre>` por instalador, el formato de `sha256sum`.
fn write_checksums(dir: &Path) -> Result<(), String> {
    let mut sums = String::new();
    let mut files = files_in(dir)?;
    files.retain(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")));
    files.sort();
    if files.is_empty() {
        return Err(format!("no hay instalador en {}", dir.display()));
    }
    for path in files {
        let hash = crate::tts_bundle::sha256_file(&path)
            .map_err(|e| format!("no se pudo leer el instalador: {e}"))?;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let _ = writeln!(sums, "{hash}  {name}");
    }
    fs::write(dir.join("SHA256SUMS"), sums)
        .map_err(|e| format!("no se pudo escribir SHA256SUMS: {e}"))
}

fn files_in(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries =
        fs::read_dir(dir).map_err(|e| format!("no se pudo leer {}: {e}", dir.display()))?;
    Ok(entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect())
}

fn copy(from: &Path, to: &Path) -> Result<(), String> {
    fs::copy(from, to)
        .map(|_| ())
        .map_err(|e| format!("no se pudo copiar {}: {e}", from.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    struct TempDir(PathBuf);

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

    fn temp(name: &str) -> TempDir {
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let count = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = env::temp_dir().join(format!(
            "syon-package-{name}-{}-{count}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }

    #[test]
    fn el_modelo_del_manifiesto_es_el_que_busca_el_engine() {
        let manifest = read_manifest(&root().join(MANIFEST)).unwrap();
        let engine = include_str!("../../crates/syon-engine/src/tts.rs");
        assert!(engine.contains(&format!("\"{}\"", manifest.model)));
    }

    /// `sync-sherpa` actualiza `ci.yml`; el instalador tiene que llevar las mismas bibliotecas.
    #[test]
    fn el_release_usa_el_mismo_sherpa_que_la_ci() {
        let read =
            |name: &str| fs::read_to_string(root().join(".github/workflows").join(name)).unwrap();
        let ci = read("ci.yml");
        let release = read("release.yml");
        let value = |key: &str| {
            let line = release
                .lines()
                .find_map(|l| l.trim_start().strip_prefix(key));
            line.unwrap().trim().to_owned()
        };
        assert!(ci.contains(&format!(
            "SHERPA_ONNX_VERSION: {}",
            value("SHERPA_ONNX_VERSION:")
        )));
        assert!(ci.contains(&format!("sherpa_sha256: {}", value("SHERPA_SHA256:"))));
    }

    #[test]
    fn genera_una_llamada_por_archivo_del_manifiesto() {
        let manifest = read_manifest(&root().join(MANIFEST)).unwrap();
        let script = model_script(&manifest).unwrap();
        assert_eq!(
            script.matches("AddModelFile(").count(),
            manifest.files.len()
        );
    }

    #[test]
    fn rechaza_un_nombre_que_romperia_el_guion() {
        let manifest = Manifest {
            model: "m".to_owned(),
            files: vec![ModelFile {
                path: "a'b".to_owned(),
                sha256: "0".repeat(64),
            }],
        };
        assert!(model_script(&manifest).is_err());
    }

    #[test]
    fn exige_las_dll_de_la_voz() {
        let dir = temp("dll");
        fs::write(dir.join("syon.exe"), b"x").unwrap();
        fs::write(dir.join("LICENSE"), b"x").unwrap();
        let error = stage_files(&dir, &dir, &dir, None, &dir.join("stage"));
        assert!(error.is_err());
    }

    #[test]
    fn escribe_las_huellas_de_los_instaladores() {
        let dir = temp("sums");
        fs::write(dir.join("a.exe"), b"abc").unwrap();
        write_checksums(&dir).unwrap();
        assert_eq!(
            fs::read_to_string(dir.join("SHA256SUMS")).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  a.exe\n"
        );
    }
}
