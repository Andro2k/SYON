//! La conexión con OBS (diseño 032): lo guardado en `obs.toml` y el enlace en marcha, que se rehace al guardar.

use crate::AppPaths;
use std::sync::{Mutex, PoisonError};
use syon_app::{ObsSettings, ObsStatus};
use syon_overlay_obs::{ObsLink, ObsTarget};
use syon_storage_credentials::TomlObsStore;
use tokio::{runtime::Handle, sync::watch};

pub(crate) struct ObsService {
    store: TomlObsStore,
    status: watch::Sender<ObsStatus>,
    link: Mutex<Option<ObsLink>>,
}

impl ObsService {
    /// Arranca con lo guardado. `overlay_port` es `None` si no hay servidor de overlays que recargar.
    pub(crate) fn start(paths: &AppPaths, runtime: &Handle, overlay_port: Option<u16>) -> Self {
        let service = Self {
            store: TomlObsStore::new(paths.obs_file()),
            status: watch::Sender::new(ObsStatus::Off),
            link: Mutex::new(None),
        };
        let settings = service.settings();
        service.apply(runtime, &settings, overlay_port);
        service
    }

    /// Lo guardado; si no se puede leer, los valores por defecto y un aviso.
    pub(crate) fn settings(&self) -> ObsSettings {
        self.store.load().unwrap_or_else(|error| {
            log::warn!("obs: no se pudieron leer los ajustes: {error}");
            ObsSettings::default()
        })
    }

    pub(crate) fn status(&self) -> ObsStatus {
        *self.status.borrow()
    }

    /// Guarda y rehace la conexión.
    pub(crate) fn save(
        &self,
        runtime: &Handle,
        settings: &ObsSettings,
        overlay_port: Option<u16>,
    ) -> Result<(), String> {
        self.store
            .save(settings)
            .map_err(|error| format!("no se pudo guardar la conexión con OBS: {error}"))?;
        self.apply(runtime, settings, overlay_port);
        Ok(())
    }

    fn apply(&self, runtime: &Handle, settings: &ObsSettings, overlay_port: Option<u16>) {
        let mut link = self.link.lock().unwrap_or_else(PoisonError::into_inner);
        *link = None;
        self.status.send_replace(ObsStatus::Off);
        if let (true, Some(overlay_port)) = (settings.enabled, overlay_port) {
            let target = ObsTarget {
                port: settings.port,
                password: settings.password.clone(),
                overlay_port,
            };
            *link = Some(ObsLink::start(runtime, target, self.status.clone()));
        }
    }
}
