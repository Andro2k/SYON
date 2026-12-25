//! Avatares de los usuarios del chat ([ADR-0043](../../../docs/adr/0043-avatares-de-usuarios-en-sqlite.md)): el engine
//! tiene el resolutor que pregunta a la API de la plataforma, baja la imagen, la guarda en `<caché>/avatars.sqlite3` y se
//! la entrega a la interfaz sin bloquearla.

use std::{path::Path, sync::Arc, time::SystemTime};
use syon_app::{AvatarDirectory, AvatarKey, AvatarResolver, AvatarStore, Resolution, prune_cutoff};
use syon_assets_http::HttpAvatarFetcher;
use syon_domain::Timestamp;
use syon_storage_sqlite::SqliteAvatarStore;
use tokio::{runtime::Handle, sync::Semaphore};

/// Archivo de los avatares dentro de la caché.
const AVATARS_FILE: &str = "avatars.sqlite3";

/// Consultas y descargas a la vez. Un chat con mucha gente nueva no debe abrir decenas de conexiones.
const MAX_CONCURRENT: usize = 2;

/// Pide avatares a un [`AvatarResolver`] desde el runtime del engine.
#[derive(Clone)]
pub(crate) struct AvatarService {
    resolver: Option<Arc<AvatarResolver>>,
    permits: Arc<Semaphore>,
}

impl AvatarService {
    /// Servicio con el almacén en `<caché>/avatars.sqlite3`. Borra en segundo plano los avatares que llevan 30 días sin
    /// renovarse. Nunca hace fallar el arranque: si no se puede crear el cliente HTTP se avisa y el chat se queda con las
    /// iniciales.
    pub(crate) fn start(cache_dir: &Path, handle: &Handle) -> Self {
        let store: Arc<dyn AvatarStore> =
            Arc::new(SqliteAvatarStore::new(cache_dir.join(AVATARS_FILE)));
        let pruning = Arc::clone(&store);
        handle.spawn_blocking(move || match pruning.prune(prune_cutoff(now())) {
            Ok(0) => {}
            Ok(removed) => log::info!("avatares: {removed} avatares viejos borrados"),
            Err(error) => log::warn!("avatares: no se pudieron borrar los viejos: {error}"),
        });
        let resolver = match HttpAvatarFetcher::new() {
            Ok(fetcher) => Some(Arc::new(AvatarResolver::new(
                store,
                Vec::new(),
                Arc::new(fetcher),
            ))),
            Err(error) => {
                log::warn!(
                    "avatares: no se pudo crear el cliente HTTP, el chat no tendrá avatares: {error}"
                );
                None
            }
        };
        Self {
            resolver,
            permits: Arc::new(Semaphore::new(MAX_CONCURRENT)),
        }
    }

    /// Registra la consulta de una plataforma, que sustituye a la anterior.
    pub(crate) fn add_directory(&self, directory: Arc<dyn AvatarDirectory>) {
        if let Some(resolver) = &self.resolver {
            resolver.add_directory(directory);
        }
    }

    /// Resuelve el avatar de `key` y entrega el resultado a `done` desde una tarea del runtime, sin bloquear a quien
    /// llama. Un fallo se anota en el registro y `done` recibe lo que haya guardado. Sin resolutor, `done` recibe un
    /// resultado vacío enseguida.
    pub(crate) fn resolve(
        &self,
        handle: &Handle,
        key: AvatarKey,
        done: impl FnOnce(Resolution) + Send + 'static,
    ) {
        let Some(resolver) = &self.resolver else {
            done(Resolution {
                avatar: None,
                warning: Some("el cliente HTTP no está disponible".to_owned()),
                updated: false,
            });
            return;
        };
        let resolver = Arc::clone(resolver);
        let permits = Arc::clone(&self.permits);
        handle.spawn(async move {
            // El semáforo nunca se cierra; si pasara, no hay nada que resolver.
            let Ok(_permit) = permits.acquire().await else {
                return;
            };
            let resolution = resolver.resolve(&key, now()).await;
            if let Some(warning) = &resolution.warning {
                log::warn!("avatares: {warning}");
            }
            if resolution.updated {
                log::info!(
                    "avatares: foto guardada de {:?} {}",
                    key.platform(),
                    key.user_id()
                );
            }
            done(resolution);
        });
    }
}

fn now() -> Timestamp {
    Timestamp::from(SystemTime::now())
}

#[cfg(test)]
mod tests {
    use super::*;
    use syon_domain::Platform;
    use tokio::sync::oneshot;

    #[tokio::test]
    async fn sin_resolutor_avisa_enseguida_y_no_entrega_avatar() {
        let service = AvatarService {
            resolver: None,
            permits: Arc::new(Semaphore::new(1)),
        };
        let (tx, rx) = oneshot::channel();
        let key = AvatarKey::new(Platform::Kick, "7").expect("id válido");

        service.resolve(&Handle::current(), key, move |resolution| {
            let _ = tx.send(resolution);
        });

        let resolution = rx.await.unwrap();
        assert_eq!(resolution.avatar, None);
        assert!(resolution.warning.is_some());
        assert!(!resolution.updated);
    }
}
