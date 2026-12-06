use sha2::{Digest, Sha256};
use std::{
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

/// Nombre del paquete de voz que verifica esta tarea.
const PACKAGE: &str = "syon-supertonic-spanish";
/// Versión de sherpa-onnx con la que se probó el modelo (ADR-0025 y ADR-0030).
const SHERPA_ONNX: &str = "2.0.3";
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

/// Comprueba el tamaño y la huella de cada archivo listado.
fn verify_files(root: &Path, files: Vec<ManifestFile>) -> Result<(), String> {
    for file in files {
        let relative = PathBuf::from(file.path);
        if relative.is_absolute()
            || relative
                .components()
                .any(|component| matches!(component, std::path::Component::ParentDir))
        {
            return Err("el manifiesto contiene una ruta no relativa".to_owned());
        }
        let path = root.join(relative);
        let bytes = fs::read(&path).map_err(|_| "falta un archivo del paquete TTS".to_owned())?;
        if bytes.len() as u64 != file.size {
            return Err("el tamaño de un archivo TTS no coincide".to_owned());
        }
        let actual = sha256_hex(&bytes);
        if actual != file.sha256.to_lowercase() {
            return Err("la huella SHA-256 de un archivo TTS no coincide".to_owned());
        }
    }
    Ok(())
}

/// Calcula el resumen SHA-256 de `data` en hexadecimal minúscula.
fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    digest
        .iter()
        .fold(String::with_capacity(digest.len() * 2), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
}

#[cfg(test)]
mod tests {
    use super::{REQUIRED_FILES, sha256_hex, verify_bundle};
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
        let manifest = manifest_for(&root.0, "syon-supertonic-spanish", "2.0.3", &REQUIRED_FILES);
        // Mismo largo y otro contenido: falla la huella.
        let same_len = "x".repeat("voice.bin".len());
        fs::write(root.0.join("voice.bin"), same_len).unwrap();
        let error = verify_bundle(&root.0, &manifest).unwrap_err();
        assert!(error.contains("huella"), "{error}");
        // Otro largo: falla el tamaño.
        fs::write(root.0.join("voice.bin"), b"corto").unwrap();
        let error = verify_bundle(&root.0, &manifest).unwrap_err();
        assert!(error.contains("tamaño"), "{error}");
    }

    #[test]
    fn rechaza_un_archivo_ausente_y_una_ruta_fuera_de_la_carpeta() {
        let root = TempDir::new("ausente");
        let manifest = manifest_for(&root.0, "syon-supertonic-spanish", "2.0.3", &REQUIRED_FILES);
        fs::remove_file(root.0.join("tts.json")).unwrap();
        let error = verify_bundle(&root.0, &manifest).unwrap_err();
        assert!(error.contains("falta"), "{error}");

        let escaping = root.0.join("escape.json");
        fs::write(
            &escaping,
            r#"{"package":"syon-supertonic-spanish","sherpa_onnx":"2.0.3","files":[{"path":"../x","sha256":"0","size":0},
            {"path":"duration_predictor.int8.onnx","sha256":"0","size":0},{"path":"text_encoder.int8.onnx","sha256":"0","size":0},
            {"path":"vector_estimator.int8.onnx","sha256":"0","size":0},{"path":"vocoder.int8.onnx","sha256":"0","size":0},
            {"path":"tts.json","sha256":"0","size":0},{"path":"unicode_indexer.bin","sha256":"0","size":0},
            {"path":"voice.bin","sha256":"0","size":0},{"path":"LICENSE-OpenRAIL-M.txt","sha256":"0","size":0}]}"#,
        )
        .unwrap();
        let error = verify_bundle(&root.0, &escaping).unwrap_err();
        assert!(error.contains("ruta no relativa"), "{error}");
    }

    /// Un manifiesto con el paquete, la versión y estos archivos; cada uno con la huella real.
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
        let manifest = manifest_for(&root.0, "syon-supertonic-spanish", "2.0.3", &REQUIRED_FILES);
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
            let manifest = manifest_for(&root.0, "syon-supertonic-spanish", "2.0.3", &paths);
            let error = verify_bundle(&root.0, &manifest).unwrap_err();
            assert!(error.contains(missing), "{error}");
        }
    }

    #[test]
    fn rechaza_otro_paquete_u_otra_version_de_sherpa_onnx() {
        let root = TempDir::new("paquete-ajeno");
        let kokoro = manifest_for(&root.0, "syon-kokoro-spanish", "2.0.3", &REQUIRED_FILES);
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
        assert!(verify_bundle(&root.0, &old).unwrap_err().contains("2.0.3"));
    }

    /// El manifiesto de ejemplo del repositorio lista todo lo requerido, con huella y tamaño de
    /// los siete archivos del modelo y de la licencia.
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

    /// La huella y el tamaño de la licencia del manifiesto son los del texto que guarda el
    /// repositorio en `docs/LICENSE-OpenRAIL-M.txt`: si alguien cambia uno sin el otro, falla.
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
