//! Imágenes de los emotes del chat ([ADR-0042](../../../docs/adr/0042-imagenes-de-emotes-en-disco.md)): el engine tiene
//! el almacén que las baja a la caché y las pide por la interfaz sin bloquearla.

use std::{path::PathBuf, sync::Arc};
use syon_app::{CoverStore, EmoteImage, ImageError, ImageStore, VideoId};
use syon_assets_http::{HttpCoverStore, HttpImageStore};
use tokio::runtime::Handle;

/// Pide imágenes de emotes a un [`ImageStore`] desde el runtime del engine.
pub(crate) struct ImageService {
    store: Option<Arc<dyn ImageStore>>,
    /// Carátulas de la música en `<caché>/covers`.
    covers: Option<Arc<dyn CoverStore>>,
}

impl ImageService {
    /// Almacén en `<caché>/images`. Nunca hace fallar el arranque: si no se puede crear el cliente HTTP se avisa y los
    /// emotes se quedan sin imagen (se ve su nombre).
    pub(crate) fn start(cache_dir: &std::path::Path) -> Self {
        let store = match HttpImageStore::new(cache_dir) {
            Ok(store) => Some(Arc::new(store) as Arc<dyn ImageStore>),
            Err(error) => {
                log::warn!(
                    "imágenes: no se pudo crear el cliente HTTP, los emotes no tendrán imagen: {error}"
                );
                None
            }
        };
        let covers = match HttpCoverStore::new(cache_dir) {
            Ok(store) => Some(Arc::new(store) as Arc<dyn CoverStore>),
            Err(error) => {
                log::warn!(
                    "imágenes: no se pudo crear el cliente HTTP, la música no tendrá carátulas: {error}"
                );
                None
            }
        };
        Self { store, covers }
    }

    /// Con un almacén dado, para las pruebas.
    #[cfg(test)]
    fn with_store(store: Arc<dyn ImageStore>) -> Self {
        Self {
            store: Some(store),
            covers: None,
        }
    }

    /// Pide la carátula de la pista `id`, que se baja de `url`, y entrega el resultado a `done` desde una tarea del
    /// runtime, sin bloquear a quien llama. Sin almacén, `done` recibe el error enseguida.
    pub(crate) fn fetch_cover(
        &self,
        handle: &Handle,
        id: VideoId,
        url: String,
        done: impl FnOnce(Result<PathBuf, ImageError>) + Send + 'static,
    ) {
        let Some(covers) = &self.covers else {
            done(Err(ImageError::Unreachable(
                "el cliente HTTP no está disponible".to_owned(),
            )));
            return;
        };
        let covers = Arc::clone(covers);
        handle.spawn(async move {
            done(covers.fetch(&id, &url).await);
        });
    }

    /// Pide la imagen de `emote` y entrega el resultado a `done` desde una tarea del runtime, sin bloquear a quien llama.
    /// Sin almacén, `done` recibe el error enseguida.
    pub(crate) fn fetch(
        &self,
        handle: &Handle,
        emote: EmoteImage,
        done: impl FnOnce(Result<PathBuf, ImageError>) + Send + 'static,
    ) {
        let Some(store) = &self.store else {
            done(Err(ImageError::Unreachable(
                "el cliente HTTP no está disponible".to_owned(),
            )));
            return;
        };
        let store = Arc::clone(store);
        handle.spawn(async move {
            done(store.fetch(&emote).await);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use syon_app::ImageFuture;
    use syon_domain::Platform;
    use tokio::sync::oneshot;

    /// Almacén de mentira: contesta una ruta fija y anota qué emotes le pidieron.
    struct FakeStore {
        asked: Mutex<Vec<EmoteImage>>,
        outcome: Result<PathBuf, ImageError>,
    }

    impl ImageStore for FakeStore {
        fn fetch<'a>(&'a self, emote: &'a EmoteImage) -> ImageFuture<'a> {
            self.asked.lock().unwrap().push(emote.clone());
            let outcome = self.outcome.clone();
            Box::pin(async move { outcome })
        }
    }

    fn emote() -> EmoteImage {
        EmoteImage::new(Platform::Twitch, "25").expect("identificador válido")
    }

    #[tokio::test]
    async fn entrega_la_ruta_que_da_el_almacen() {
        let store = Arc::new(FakeStore {
            asked: Mutex::new(Vec::new()),
            outcome: Ok(PathBuf::from("images/twitch/25.png")),
        });
        let service = ImageService::with_store(store.clone());
        let (tx, rx) = oneshot::channel();

        service.fetch(&Handle::current(), emote(), move |result| {
            let _ = tx.send(result);
        });

        assert_eq!(rx.await.unwrap(), Ok(PathBuf::from("images/twitch/25.png")));
        assert_eq!(*store.asked.lock().unwrap(), [emote()]);
    }

    #[tokio::test]
    async fn entrega_el_error_del_almacen() {
        let store = Arc::new(FakeStore {
            asked: Mutex::new(Vec::new()),
            outcome: Err(ImageError::Rejected(404)),
        });
        let service = ImageService::with_store(store);
        let (tx, rx) = oneshot::channel();

        service.fetch(&Handle::current(), emote(), move |result| {
            let _ = tx.send(result);
        });

        assert_eq!(rx.await.unwrap(), Err(ImageError::Rejected(404)));
    }

    #[tokio::test]
    async fn sin_almacen_avisa_enseguida() {
        let service = ImageService {
            store: None,
            covers: None,
        };
        let (tx, rx) = oneshot::channel();

        service.fetch(&Handle::current(), emote(), move |result| {
            let _ = tx.send(result);
        });

        assert!(matches!(rx.await.unwrap(), Err(ImageError::Unreachable(_))));
    }
}
