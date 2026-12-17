//! Descarga del instalador y verificación de su firma (diseño 020, sección 5; ADR-0054).

use minisign_verify::{PublicKey, Signature};
use reqwest::{Client, redirect::Policy};
use sha2::{Digest, Sha256};
use std::{fmt::Write, fs, path::Path, time::Duration};
use syon_app::{DownloadError, DownloadFuture, UpdateDownloader, UpdateError, Version};

/// Clave pública de minisign con la que el autor firma cada release (id 69B62B350930D3B9).
const PUBLIC_KEY: &str = "RWS50zAJNSu2aQk/8i0qFuoejS02KWdanmU+yXT4c/xXZ4+EduXhfAPe";
const DOWNLOADS: &str = "https://github.com/Andro2k/syon/releases/download";
const SUMS: &str = "SHA256SUMS";
const SIGNATURE: &str = "SHA256SUMS.minisig";
/// Topes de tamaño: un archivo mayor no es el que se publicó.
const MAX_SUMS: usize = 64 * 1024;
const MAX_INSTALLER: usize = 300 * 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const TOTAL_TIMEOUT: Duration = Duration::from_secs(600);

/// Implementa [`UpdateDownloader`] contra los adjuntos de GitHub Releases.
pub struct GithubInstaller {
    client: Client,
    key: PublicKey,
}

impl GithubInstaller {
    /// El que confía en las versiones que firma el autor de SYON.
    ///
    /// # Errors
    ///
    /// Si no se puede preparar TLS.
    pub fn official() -> Result<Self, DownloadError> {
        Self::new(PUBLIC_KEY)
    }

    /// `public_key` es la clave pública de minisign del autor, en base64.
    ///
    /// # Errors
    ///
    /// Si la clave no es válida o no se puede preparar TLS.
    pub fn new(public_key: &str) -> Result<Self, DownloadError> {
        let key = PublicKey::from_base64(public_key)
            .map_err(|_| DownloadError::Untrusted("la clave pública no es válida"))?;
        // GitHub redirige los adjuntos a su almacén; no se sigue ningún otro destino.
        let redirects = Policy::custom(|attempt| {
            let url = attempt.url();
            let trusted = url.scheme() == "https" && url.host_str().is_some_and(trusted_host);
            if trusted && attempt.previous().len() < 5 {
                attempt.follow()
            } else {
                attempt.stop()
            }
        });
        let client = Client::builder()
            .redirect(redirects)
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(TOTAL_TIMEOUT)
            .user_agent(crate::USER_AGENT)
            .build()
            .map_err(|error| fetch_error(&error))?;
        Ok(Self { client, key })
    }

    async fn get(&self, url: &str, limit: usize) -> Result<Vec<u8>, DownloadError> {
        let mut response = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|error| fetch_error(&error))?;
        if !response.status().is_success() {
            let status = response.status().as_u16();
            return Err(DownloadError::Fetch(UpdateError::Rejected(status)));
        }
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|e| fetch_error(&e))? {
            if body.len() + chunk.len() > limit {
                return Err(DownloadError::Untrusted("el archivo es demasiado grande"));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(body)
    }

    async fn fetch(
        &self,
        version: Version,
        dir: &Path,
    ) -> Result<std::path::PathBuf, DownloadError> {
        let base = format!("{DOWNLOADS}/v{version}");
        let name = format!("SYON-{version}-setup.exe");
        let sums = self.get(&format!("{base}/{SUMS}"), MAX_SUMS).await?;
        let signature = self.get(&format!("{base}/{SIGNATURE}"), MAX_SUMS).await?;
        // La firma se comprueba antes de bajar el instalador.
        let expected = signed_hash(&self.key, &sums, &signature, &name)?;
        let installer = self.get(&format!("{base}/{name}"), MAX_INSTALLER).await?;
        check_hash(&installer, &expected)?;

        let io = |error: std::io::Error| DownloadError::Io(error.to_string());
        fs::create_dir_all(dir).map_err(io)?;
        let path = dir.join(&name);
        let partial = dir.join(format!("{name}.part"));
        fs::write(&partial, installer).map_err(io)?;
        fs::rename(&partial, &path).map_err(io)?;
        Ok(path)
    }
}

impl UpdateDownloader for GithubInstaller {
    fn download<'a>(&'a self, version: Version, dir: &'a Path) -> DownloadFuture<'a> {
        Box::pin(self.fetch(version, dir))
    }
}

fn fetch_error(error: &reqwest::Error) -> DownloadError {
    DownloadError::Fetch(UpdateError::Unreachable(error.to_string()))
}

fn trusted_host(host: &str) -> bool {
    host == "github.com" || host.ends_with(".githubusercontent.com")
}

/// La huella de `name` según una lista cuya firma es válida.
fn signed_hash(
    key: &PublicKey,
    sums: &[u8],
    signature: &[u8],
    name: &str,
) -> Result<String, DownloadError> {
    let invalid = DownloadError::Untrusted("la firma no es válida");
    let signature = std::str::from_utf8(signature)
        .ok()
        .and_then(|text| Signature::decode(text).ok())
        .ok_or_else(|| invalid.clone())?;
    key.verify(sums, &signature, false).map_err(|_| invalid)?;
    String::from_utf8_lossy(sums)
        .lines()
        .filter_map(|line| line.split_once("  "))
        .find(|(_, file)| *file == name)
        .map(|(hash, _)| hash.to_ascii_lowercase())
        .ok_or(DownloadError::Untrusted(
            "la lista no incluye el instalador",
        ))
}

fn check_hash(bytes: &[u8], expected: &str) -> Result<(), DownloadError> {
    let mut actual = String::new();
    for byte in Sha256::digest(bytes) {
        let _ = write!(actual, "{byte:02x}");
    }
    if actual == expected {
        Ok(())
    } else {
        Err(DownloadError::Untrusted("la huella no coincide"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Generados con una clave de un solo uso, ajena a la de publicación.
    const KEY: &str = "RWTtHC9RNJ8jq6mv6yTEZOPuCNkxOT06dq3EgP55bti2h3TM3FKGMJxv";
    const SIGNATURE_TEXT: &str = "untrusted comment: prueba\nRUTtHC9RNJ8jq8Gbs+kHhap1HGNWptb3D2CC7ycQFH3e3HzqwuuKTfEsT1emsyveAxmxxbdNT5FJOYLLvOk5xLZ16XtgmkzAHwk=\ntrusted comment: prueba\nPlB/ZoUIlU4QfniqROsuT5HBONh08dLQ9X8dexcIbAYjMb6Mv9Z+SJOepAruj1Kr9b2H9Ugj6lN6ed7hfB+uDA==\n";
    const LIST: &str =
        "662feeabc5da1a89940380b1d87127fdead764aa90f6f22e75c25a700be65e17  SYON-1.2.3-setup.exe\n";
    const NAME: &str = "SYON-1.2.3-setup.exe";

    fn hash_of(list: &str, name: &str) -> Result<String, DownloadError> {
        let key = PublicKey::from_base64(KEY).unwrap();
        signed_hash(&key, list.as_bytes(), SIGNATURE_TEXT.as_bytes(), name)
    }

    #[test]
    fn entrega_la_huella_de_una_lista_bien_firmada() {
        let hash = hash_of(LIST, NAME).unwrap();
        assert!(check_hash(b"instalador de prueba", &hash).is_ok());
        assert!(check_hash(b"otro contenido", &hash).is_err());
    }

    #[test]
    fn rechaza_una_lista_cambiada_u_otra_version() {
        assert!(hash_of(&LIST.replace("1.2.3", "9.9.9"), NAME).is_err());
        assert!(hash_of(LIST, "SYON-9.9.9-setup.exe").is_err());
    }

    /// Firma real de `v0.10.0`, hecha en Windows (saltos de línea `\r\n`) con la clave de publicación.
    #[test]
    fn acepta_la_firma_publicada_de_la_version_0_10_0() {
        let key = PublicKey::from_base64(PUBLIC_KEY).unwrap();
        let list = "89ee54d3a07334ba02079c0ac172741471664596b369274de244e1d7530e0fb4  SYON-0.10.0-setup.exe\n";
        let signature = "untrusted comment: signature from minisign secret key\r\nRUS50zAJNSu2ab7VZdmCaGnUkIYnsKedTD/ZYE8lm/Mo8JeCp+R+GAhkG5CxXrIOaxopHro9PT2yOaNcxyUEf6Om4n9zU18kNAk=\r\ntrusted comment: timestamp:1797539655	file:SHA256SUMS	hashed\r\n29daX31NID2oHG+bLI8fg/c1GxywaXz0j5jgUN0gWk+fOXhGJWtBLmERgJChAWj93o16MZ90e4iXy8LAPfM4Aw==\r\n";
        let hash = signed_hash(
            &key,
            list.as_bytes(),
            signature.as_bytes(),
            "SYON-0.10.0-setup.exe",
        );
        assert_eq!(
            hash.unwrap(),
            "89ee54d3a07334ba02079c0ac172741471664596b369274de244e1d7530e0fb4"
        );
    }

    #[test]
    fn la_clave_de_publicacion_se_puede_leer() {
        assert!(PublicKey::from_base64(PUBLIC_KEY).is_ok());
    }

    #[test]
    fn solo_confia_en_github() {
        assert!(trusted_host("objects.githubusercontent.com"));
        assert!(!trusted_host("githubusercontent.com.example.org"));
    }
}
