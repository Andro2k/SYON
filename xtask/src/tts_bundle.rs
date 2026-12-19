use sha2::{Digest, Sha256};
use std::{
    fmt::Write,
    fs,
    io::{self, Read},
    path::{Component, Path},
};

/// Nombre del paquete de voz que verifica esta tarea.
const PACKAGE: &str = "syon-supertonic-spanish";
/// Versión de sherpa-onnx con la que se probó el modelo (ADR-0025 y ADR-0030).
const SHERPA_ONNX: &str = "2.0.4";
/// Texto de la licencia OpenRAIL-M del modelo. Los pesos van con esa licencia, no con el MIT del
/// código de ejemplo, así que el paquete no es válido sin él (ADR-0030, decisión 5).
const LICENSE_FILE: &str = "LICENSE-OpenRAIL-M.txt";
/// Archivos que debe listar el manifiesto: los siete del modelo y la licencia.
const REQUIRED_FILES: [&str; 8] = [
    "duration_predictor.int8.onnx",
    "text_encoder.int8.onnx",
    "vector_estimator.int8.onnx",
    "vocoder.int8.onnx",
    "tts.json",
    "unicode_indexer.bin",
    "voice.bin",
    LICENSE_FILE,
];

#[derive(serde::Deserialize)]
struct BundleManifest {
    #[serde(default)]
    package: String,
    #[serde(default)]
    sherpa_onnx: String,
    files: Vec<ManifestFile>,
}

#[derive(serde::Deserialize)]
struct ManifestFile {
    path: String,
    sha256: String,
    size: u64,
}

/// Verifica que un paquete TTS coincide con su manifiesto sin tocar internet.
pub fn verify_bundle(root: &Path, manifest_path: &Path) -> Result<(), String> {
    let raw = fs::read(manifest_path)
        .map_err(|_| "no se pudo leer el manifiesto del paquete TTS".to_owned())?;
    let manifest: BundleManifest = serde_json::from_slice(&raw)
        .map_err(|_| "el manifiesto del paquete TTS no es JSON válido".to_owned())?;
    check_manifest(&manifest)?;
    verify_files(root, manifest.files)
}

/// Comprueba el paquete, la versión de sherpa-onnx y que no falte ningún archivo requerido.
fn check_manifest(manifest: &BundleManifest) -> Result<(), String> {
    if manifest.package != PACKAGE {
        return Err(format!("el manifiesto no es del paquete {PACKAGE}"));
    }
    if manifest.sherpa_onnx != SHERPA_ONNX {
        return Err(format!(
            "el manifiesto no es para sherpa-onnx {SHERPA_ONNX}"
        ));
    }
    for required in REQUIRED_FILES {
        if !manifest.files.iter().any(|file| file.path == required) {
            return Err(format!(
                "el manifiesto no lista el archivo requerido {required}"
            ));
        }
    }
    Ok(())
}

/// Comprueba el tamaño y la huella de cada archivo listado sin cargarlo entero en memoria.
fn verify_files(root: &Path, files: Vec<ManifestFile>) -> Result<(), String> {
    for file in files {
        let relative = Path::new(&file.path);
        if relative.as_os_str().is_empty()
            || !relative
                .components()
                .all(|component| matches!(component, Component::Normal(_)))
        {
            return Err(format!(
                "el manifiesto contiene una ruta no relativa: {}",
                file.path
            ));
        }
        let path = root.join(relative);
        let meta = fs::metadata(&path)
            .map_err(|_| format!("falta el archivo del paquete TTS: {}", file.path))?;
        if meta.len() != file.size {
            return Err(format!(
                "el tamaño del archivo TTS no coincide: {}",
                file.path
            ));
        }
        let actual = sha256_file(&path)
            .map_err(|_| format!("no se pudo leer el archivo del paquete TTS: {}", file.path))?;
        if actual != file.sha256.to_lowercase() {
            return Err(format!(
                "la huella SHA-256 del archivo TTS no coincide: {}",
                file.path
            ));
        }
    }
    Ok(())
}

/// Calcula el resumen SHA-256 de `data` en hexadecimal minúscula.
#[cfg(test)]
fn sha256_hex(data: &[u8]) -> String {
    hex_digest(&Sha256::digest(data))
}

/// Calcula el resumen SHA-256 de un archivo por bloques, sin cargarlo entero en memoria.
pub(crate) fn sha256_file(path: &Path) -> io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buf)?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }
    Ok(hex_digest(&hasher.finalize()))
}

fn hex_digest(digest: &[u8]) -> String {
    digest
        .iter()
        .fold(String::with_capacity(digest.len() * 2), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
}

#[cfg(test)]
mod tests {
    use super::{REQUIRED_FILES, SHERPA_ONNX, sha256_hex, verify_bundle};
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let count = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "syon-tts-bundle-{}-{count}-{name}",
                std::process::id()
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn rechaza_un_archivo_con_huella_o_tamano_incorrectos() {
        let root = TempDir::new("huella");
        let manifest = manifest_for(
            &root.0,
            "syon-supertonic-spanish",
            SHERPA_ONNX,
            &REQUIRED_FILES,
        );
        let same_len = "x".repeat("voice.bin".len());
        fs::write(root.0.join("voice.bin"), same_len).unwrap();
        let error = verify_bundle(&root.0, &manifest).unwrap_err();
        assert!(error.contains("huella"), "{error}");

        fs::write(root.0.join("voice.bin"), b"corto").unwrap();
        let error = verify_bundle(&root.0, &manifest).unwrap_err();
        assert!(error.contains("tamaño"), "{error}");
    }

    #[test]
    fn rechaza_un_archivo_ausente_y_una_ruta_fuera_de_la_carpeta() {
        let root = TempDir::new("ausente");
        let manifest = manifest_for(
            &root.0,
            "syon-supertonic-spanish",
            SHERPA_ONNX,
            &REQUIRED_FILES,
        );
        fs::remove_file(root.0.join("tts.json")).unwrap();
        let error = verify_bundle(&root.0, &manifest).unwrap_err();
        assert!(error.contains("falta"), "{error}");

        let escaping = root.0.join("escape.json");
        fs::write(
            &escaping,
            format!(
                r#"{{"package":"syon-supertonic-spanish","sherpa_onnx":"{SHERPA_ONNX}","files":[{{"path":"../x","sha256":"0","size":0}},
            {{"path":"duration_predictor.int8.onnx","sha256":"0","size":0}},{{"path":"text_encoder.int8.onnx","sha256":"0","size":0}},
            {{"path":"vector_estimator.int8.onnx","sha256":"0","size":0}},{{"path":"vocoder.int8.onnx","sha256":"0","size":0}},
            {{"path":"tts.json","sha256":"0","size":0}},{{"path":"unicode_indexer.bin","sha256":"0","size":0}},
            {{"path":"voice.bin","sha256":"0","size":0}},{{"path":"LICENSE-OpenRAIL-M.txt","sha256":"0","size":0}}]}}"#
            ),
        )
        .unwrap();
        let error = verify_bundle(&root.0, &escaping).unwrap_err();
        assert!(error.contains("ruta no relativa"), "{error}");
    }

    fn manifest_for(
        root: &std::path::Path,
        package: &str,
        sherpa: &str,
        paths: &[&str],
    ) -> PathBuf {
        let files: Vec<String> = paths
            .iter()
            .map(|path| {
                fs::write(root.join(path), path.as_bytes()).unwrap();
                let sha256 = sha256_hex(path.as_bytes());
                format!(
                    r#"{{"path":"{path}","sha256":"{sha256}","size":{}}}"#,
                    path.len()
                )
            })
            .collect();
        let manifest = root.join("manifest.json");
        fs::write(
            &manifest,
            format!(
                r#"{{"package":"{package}","sherpa_onnx":"{sherpa}","files":[{}]}}"#,
                files.join(",")
            ),
        )
        .unwrap();
        manifest
    }

    #[test]
    fn acepta_un_paquete_completo_de_supertonic() {
        let root = TempDir::new("paquete-completo");
        let manifest = manifest_for(
            &root.0,
            "syon-supertonic-spanish",
            SHERPA_ONNX,
            &REQUIRED_FILES,
        );
        assert_eq!(verify_bundle(&root.0, &manifest), Ok(()));
    }

    #[test]
    fn rechaza_un_paquete_sin_la_licencia_o_sin_cualquier_archivo_del_modelo() {
        for missing in REQUIRED_FILES {
            let root = TempDir::new("paquete-sin-archivo");
            let paths: Vec<&str> = REQUIRED_FILES
                .iter()
                .copied()
                .filter(|path| *path != missing)
                .collect();
            let manifest = manifest_for(&root.0, "syon-supertonic-spanish", SHERPA_ONNX, &paths);
            let error = verify_bundle(&root.0, &manifest).unwrap_err();
            assert!(error.contains(missing), "{error}");
        }
    }

    #[test]
    fn rechaza_otro_paquete_u_otra_version_de_sherpa_onnx() {
        let root = TempDir::new("paquete-ajeno");
        let kokoro = manifest_for(&root.0, "syon-kokoro-spanish", SHERPA_ONNX, &REQUIRED_FILES);
        assert!(
            verify_bundle(&root.0, &kokoro)
                .unwrap_err()
                .contains("paquete")
        );
        let old = manifest_for(
            &root.0,
            "syon-supertonic-spanish",
            "1.12.0",
            &REQUIRED_FILES,
        );
        assert!(
            verify_bundle(&root.0, &old)
                .unwrap_err()
                .contains(SHERPA_ONNX)
        );
    }

    #[test]
    fn el_manifiesto_de_ejemplo_lista_todo_lo_requerido() {
        let raw = include_str!("../../docs/tts-package-manifest.example.json");
        let manifest: super::BundleManifest = serde_json::from_str(raw).unwrap();
        super::check_manifest(&manifest).unwrap();
        for file in &manifest.files {
            assert_eq!(file.sha256.len(), 64, "{}", file.path);
            assert!(file.size > 0, "{}", file.path);
        }
    }

    #[test]
    fn el_manifiesto_de_ejemplo_describe_la_licencia_del_repositorio() {
        let raw = include_str!("../../docs/tts-package-manifest.example.json");
        let manifest: super::BundleManifest = serde_json::from_str(raw).unwrap();
        let license = include_bytes!("../../docs/LICENSE-OpenRAIL-M.txt");
        let entry = manifest
            .files
            .iter()
            .find(|file| file.path == super::LICENSE_FILE)
            .expect("el manifiesto lista la licencia");
        assert_eq!(entry.size, license.len() as u64);
        assert_eq!(entry.sha256, sha256_hex(license));
    }
}
