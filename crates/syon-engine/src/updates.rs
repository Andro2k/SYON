//! Búsqueda de actualizaciones (ADR-0050).

use syon_app::{UpdateSource, UpdateStatus, Version};
use syon_update_github::GithubReleases;
use tokio::runtime::Handle;

/// Acceso desde un hilo que no corre en el runtime asíncrono.
pub struct Updates {
    runtime: Handle,
}

impl Updates {
    pub(crate) fn new(runtime: Handle) -> Self {
        Self { runtime }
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
