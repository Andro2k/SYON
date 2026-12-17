//! Registro de los catálogos de recompensas de puntos de cada plataforma (uno por plataforma, el de la sesión
//! iniciada). Lo llena `Engine::start_platforms` junto al emisor de chat y lo consulta la interfaz para
//! elegir una recompensa ya creada.

use std::sync::{Arc, Mutex, PoisonError};
use syon_app::{CatalogError, NewReward, PlatformReward, RewardCatalog};
use syon_domain::Platform;
use tokio::runtime::Handle;

/// Catálogos registrados. Clonar comparte el registro.
#[derive(Clone, Default)]
pub(crate) struct RewardCatalogs {
    catalogs: Arc<Mutex<Vec<Arc<dyn RewardCatalog>>>>,
}

impl RewardCatalogs {
    /// Registra el catálogo de su plataforma, sustituyendo el anterior de esa plataforma.
    pub(crate) fn add(&self, catalog: Arc<dyn RewardCatalog>) {
        let platform = catalog.platform();
        let mut catalogs = self.catalogs.lock().unwrap_or_else(PoisonError::into_inner);
        catalogs.retain(|existing| existing.platform() != platform);
        catalogs.push(catalog);
        log::info!("engine: catálogo de recompensas de {platform:?} registrado");
    }

    /// Quita el catálogo de `platform`, si lo hay.
    pub(crate) fn remove(&self, platform: Platform) {
        self.catalogs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|catalog| catalog.platform() != platform);
    }

    /// Catálogo registrado de `platform`, si lo hay.
    pub(crate) fn get(&self, platform: Platform) -> Option<Arc<dyn RewardCatalog>> {
        self.catalogs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|catalog| catalog.platform() == platform)
            .cloned()
    }

    /// Pide las recompensas de `platform` en el runtime y entrega el resultado a `done`. Sin catálogo
    /// registrado (plataforma apagada o sin sesión) llama a `done` enseguida con
    /// [`CatalogError::NotAvailable`].
    pub(crate) fn list(
        &self,
        runtime: &Handle,
        platform: Platform,
        done: impl FnOnce(Result<Vec<PlatformReward>, CatalogError>) + Send + 'static,
    ) {
        match self.get(platform) {
            Some(catalog) => {
                runtime.spawn(async move { done(catalog.list().await) });
            }
            None => done(Err(CatalogError::NotAvailable)),
        }
    }

    /// Crea `reward`, o cambia la `id`, en `platform` y entrega a `done` la lista ya actualizada, o el motivo del fallo.
    pub(crate) fn save(
        &self,
        runtime: &Handle,
        platform: Platform,
        id: Option<String>,
        reward: NewReward,
        done: impl FnOnce(Result<Vec<PlatformReward>, String>) + Send + 'static,
    ) {
        match self.get(platform) {
            Some(catalog) => {
                runtime.spawn(async move {
                    let saved = match &id {
                        Some(id) => catalog.update(id, &reward).await,
                        None => catalog.create(&reward).await,
                    };
                    let result = match saved {
                        Ok(()) => catalog.list().await.map_err(|error| error.to_string()),
                        Err(error) => Err(error),
                    };
                    done(result);
                });
            }
            None => done(Err(CatalogError::NotAvailable.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use syon_app::CatalogFuture;
    use tokio::runtime::Runtime;

    struct Fake {
        platform: Platform,
        title: &'static str,
    }

    impl RewardCatalog for Fake {
        fn platform(&self) -> Platform {
            self.platform
        }

        fn list<'a>(&'a self) -> CatalogFuture<'a> {
            let title = self.title;
            Box::pin(async move {
                Ok(vec![PlatformReward {
                    id: "1".to_owned(),
                    title: title.to_owned(),
                    cost: None,
                    enabled: true,
                    description: String::new(),
                    color: String::new(),
                    requires_input: false,
                    editable: true,
                }])
            })
        }
    }

    fn ask(
        catalogs: &RewardCatalogs,
        runtime: &Runtime,
        platform: Platform,
    ) -> Result<Vec<PlatformReward>, CatalogError> {
        let (tx, rx) = mpsc::channel();
        catalogs.list(runtime.handle(), platform, move |result| {
            tx.send(result).unwrap();
        });
        rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap()
    }

    #[test]
    fn sin_catalogo_dice_que_no_esta_disponible_sin_esperar() {
        let runtime = Runtime::new().unwrap();
        let catalogs = RewardCatalogs::default();
        assert_eq!(
            ask(&catalogs, &runtime, Platform::Kick),
            Err(CatalogError::NotAvailable)
        );
    }

    #[test]
    fn cada_plataforma_responde_con_su_catalogo_y_registrar_otra_vez_sustituye() {
        let runtime = Runtime::new().unwrap();
        let catalogs = RewardCatalogs::default();
        catalogs.add(Arc::new(Fake {
            platform: Platform::Kick,
            title: "de Kick",
        }));
        catalogs.add(Arc::new(Fake {
            platform: Platform::Twitch,
            title: "de Twitch",
        }));
        assert_eq!(
            ask(&catalogs, &runtime, Platform::Kick).unwrap()[0].title,
            "de Kick"
        );
        assert_eq!(
            ask(&catalogs, &runtime, Platform::Twitch).unwrap()[0].title,
            "de Twitch"
        );

        catalogs.add(Arc::new(Fake {
            platform: Platform::Kick,
            title: "nuevo de Kick",
        }));
        assert_eq!(
            ask(&catalogs, &runtime, Platform::Kick).unwrap()[0].title,
            "nuevo de Kick"
        );
        assert_eq!(catalogs.catalogs.lock().unwrap().len(), 2);
    }
}
