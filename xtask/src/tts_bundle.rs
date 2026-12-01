use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(serde::Deserialize)]
struct BundleManifest {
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
    for file in manifest.files {
        let relative = PathBuf::from(file.path);
        if relative.is_absolute()
            || relative.components().any(|component| {
                matches!(component, std::path::Component::ParentDir)
            })
        {
            return Err("el manifiesto contiene una ruta no relativa".to_owned());
        }
        let path = root.join(relative);
        let bytes = fs::read(&path)
            .map_err(|_| "falta un archivo del paquete TTS".to_owned())?;
        if bytes.len() as u64 != file.size {
            return Err("el tamaño de un archivo TTS no coincide".to_owned());
        }
        let actual = format!("{:x}", Sha256::digest(&bytes));
        if actual != file.sha256.to_lowercase() {
            return Err("la huella SHA-256 de un archivo TTS no coincide".to_owned());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::verify_bundle;
    use sha2::Digest;
    use std::{fs, path::PathBuf, sync::atomic::{AtomicU64, Ordering}};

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
    fn rechaza_un_archivo_con_huella_incorrecta() {
        let root = TempDir::new("huella");
        let file = root.0.join("model.onnx");
        fs::write(&file, b"modelo").unwrap();
        let manifest = root.0.join("manifest.json");
        fs::write(
            &manifest,
            r#"{"files":[{"path":"model.onnx","sha256":"000000","size":6}]}"#,
        )
        .unwrap();
        assert!(verify_bundle(&root.0, &manifest).is_err());
    }

    #[test]
    fn acepta_un_archivo_con_huella_correcta() {
        let root = TempDir::new("correcto");
        let file = root.0.join("model.onnx");
        fs::write(&file, b"modelo").unwrap();
        let sha256 = format!("{:x}", sha2::Sha256::digest(b"modelo"));
        let manifest = root.0.join("manifest.json");
        fs::write(
            &manifest,
            format!(
                r#"{{"files":[{{"path":"model.onnx","sha256":"{sha256}","size":6}}]}}"#
            ),
        )
        .unwrap();
        assert!(verify_bundle(&root.0, &manifest).is_ok());
    }
}
