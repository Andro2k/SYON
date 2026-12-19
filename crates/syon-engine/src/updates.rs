//! Búsqueda e instalación de actualizaciones (ADR-0050 y ADR-0054).

use std::{path::PathBuf, process::Command};
use syon_app::{
    Contributor, ContributorSource, DownloadError, UpdateDownloader, UpdateSource, UpdateStatus,
    Version,
};
use syon_update_github::{GithubContributors, GithubInstaller, GithubReleases};
use tokio::runtime::Handle;

/// Acceso desde un hilo que no corre en el runtime asíncrono.
pub struct Updates {
    runtime: Handle,
    downloads: PathBuf,
}

impl Updates {
    pub(crate) fn new(runtime: Handle, downloads: PathBuf) -> Self {
        Self { runtime, downloads }
    }

    /// Baja el instalador de `version`, comprueba su firma y lo lanza en modo silencioso. Quien llama cierra SYON.
    /// Bloquea el hilo: nunca desde el de dibujo.
    ///
    /// # Errors
    ///
    /// Si la descarga o la firma fallan, o no se puede lanzar el instalador. Queda también en el log.
    pub fn install_blocking(&self, version: Version) -> Result<(), String> {
        self.runtime
            .block_on(async {
                let installer = GithubInstaller::official()?;
                installer.download(version, &self.downloads).await
            })
            .map_err(|error: DownloadError| error.to_string())
            .and_then(|path| {
                Command::new(path)
                    .arg("/SILENT")
                    .spawn()
                    .map(drop)
                    .map_err(|error| format!("no se pudo abrir el instalador: {error}"))
            })
            .inspect_err(|error| log::warn!("actualizaciones: {error}"))
    }

    /// Las notas, en Markdown, de la versión `version`; `None` si GitHub no tiene un release con ese número. Bloquea el
    /// hilo: nunca desde el de dibujo.
    ///
    /// # Errors
    ///
    /// Si GitHub no contesta como se espera. Queda también en el log.
    pub fn notes_blocking(&self, version: Version) -> Result<Option<String>, String> {
        self.runtime
            .block_on(async { GithubReleases::new()?.notes(version).await })
            .map_err(|error| {
                log::warn!("actualizaciones: notas de {version}: {error}");
                error.to_string()
            })
    }

    /// Quién contribuye al repositorio, con su imagen. Bloquea el hilo: nunca desde el de dibujo.
    ///
    /// # Errors
    ///
    /// Si GitHub no contesta como se espera. Queda también en el log.
    pub fn contributors_blocking(&self) -> Result<Vec<Contributor>, String> {
        self.runtime
            .block_on(async { GithubContributors::new()?.contributors().await })
            .map_err(|error| {
                log::warn!("actualizaciones: colaboradores: {error}");
                error.to_string()
            })
    }

    /// Compara `current` con la última versión publicada. Bloquea el hilo: nunca desde el de dibujo.
    ///
    /// # Errors
    ///
    /// Si `current` no es una versión o GitHub no contesta como se espera. Queda también en el log.
    pub fn check_blocking(&self, current: &str) -> Result<UpdateStatus, String> {
        let current =
            Version::parse(current).ok_or_else(|| format!("versión no válida: {current}"))?;
        self.runtime
            .block_on(async { GithubReleases::new()?.latest().await })
            .map(|latest| UpdateStatus::of(current, latest))
            .map_err(|error| {
                log::warn!("actualizaciones: {error}");
                error.to_string()
            })
    }
}
