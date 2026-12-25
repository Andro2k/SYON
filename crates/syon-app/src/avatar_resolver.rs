//! Caso de uso que entrega el avatar de un usuario del chat: lo lee del almacén, y si falta o está viejo lo pide a la
//! API de la plataforma, lo descarga y lo guarda ([ADR-0043](../../../docs/adr/0043-avatares-de-usuarios-en-sqlite.md)).
//! No toca el reloj ni la red: recibe la hora y habla con los puertos, así que se prueba con dobles.

use crate::{AvatarDirectory, AvatarFetcher, AvatarKey, AvatarStore, StoredAvatar};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, PoisonError},
};
use syon_domain::{Platform, Timestamp};

/// Espera antes de volver a preguntar por un usuario que no tiene avatar: 10 minutos.
pub const MISSING_RETRY_MS: i64 = 10 * 60 * 1000;

/// Espera antes de volver a intentarlo tras un fallo de la API, la red o el almacén: 2 minutos.
pub const FAILURE_RETRY_MS: i64 = 2 * 60 * 1000;

/// Usuarios que se recuerdan como «no preguntar todavía». Pasado el tope se olvidan los que ya cumplieron la espera.
const MAX_REMEMBERED: usize = 4096;

/// Lo que entrega [`AvatarResolver::resolve`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolution {
    /// El avatar que se puede dibujar ahora: el nuevo, o el guardado aunque esté viejo si no se pudo renovar.
    pub avatar: Option<StoredAvatar>,
    /// Si algo falló, qué fue, para el registro. Un usuario sin avatar no es un fallo.
    pub warning: Option<String>,
    /// `true` si esta llamada guardó un avatar nuevo o renovado, que la interfaz aún no ha visto.
    pub updated: bool,
}

impl Resolution {
    fn of(avatar: Option<StoredAvatar>) -> Self {
        Self {
            avatar,
            warning: None,
            updated: false,
        }
    }
}

#[derive(Default)]
struct State {
    in_flight: HashSet<AvatarKey>,
    /// Hasta cuándo no se vuelve a intentar con cada usuario (milisegundos Unix).
    retry_at: HashMap<AvatarKey, i64>,
}

/// Entrega avatares de usuarios del chat.
pub struct AvatarResolver {
    store: Arc<dyn AvatarStore>,
    directories: Mutex<Vec<Arc<dyn AvatarDirectory>>>,
    fetcher: Arc<dyn AvatarFetcher>,
    state: Mutex<State>,
}

/// Marca a un usuario como «en curso» mientras vive, y lo suelta al caerse.
struct InFlight<'a> {
    resolver: &'a AvatarResolver,
    key: &'a AvatarKey,
}

impl Drop for InFlight<'_> {
    fn drop(&mut self) {
        self.resolver.state().in_flight.remove(self.key);
    }
}

impl AvatarResolver {
    /// Resolutor con el almacén, una consulta por plataforma y el descargador dados.
    #[must_use]
    pub fn new(
        store: Arc<dyn AvatarStore>,
        directories: Vec<Arc<dyn AvatarDirectory>>,
        fetcher: Arc<dyn AvatarFetcher>,
    ) -> Self {
        Self {
            store,
            directories: Mutex::new(directories),
            fetcher,
            state: Mutex::new(State::default()),
        }
    }

    /// Registra la consulta de su plataforma, sustituyendo la anterior (por ejemplo, al iniciar otra sesión).
    pub fn add_directory(&self, directory: Arc<dyn AvatarDirectory>) {
        let platform = directory.platform();
        let mut directories = self
            .directories
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        directories.retain(|existing| existing.platform() != platform);
        directories.push(directory);
    }

    fn directory_for(&self, platform: Platform) -> Option<Arc<dyn AvatarDirectory>> {
        self.directories
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|directory| directory.platform() == platform)
            .cloned()
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Intenta reservar a `key`: falla si ya hay otra tarea con él o si todavía está en espera.
    fn begin<'a>(&'a self, key: &'a AvatarKey, now: Timestamp) -> Option<InFlight<'a>> {
        let mut state = self.state();
        if state.in_flight.contains(key)
            || state
                .retry_at
                .get(key)
                .is_some_and(|until| *until > now.as_unix_ms())
        {
            return None;
        }
        state.in_flight.insert(key.clone());
        drop(state);
        Some(InFlight {
            resolver: self,
            key,
        })
    }

    fn retry_after(&self, key: &AvatarKey, now: Timestamp, wait_ms: i64) {
        let mut state = self.state();
        if state.retry_at.len() >= MAX_REMEMBERED {
            state.retry_at.retain(|_, until| *until > now.as_unix_ms());
        }
        state
            .retry_at
            .insert(key.clone(), now.as_unix_ms().saturating_add(wait_ms));
    }

    /// El avatar de `key` a la hora `now`.
    ///
    /// Con un avatar guardado y reciente no pregunta nada. Si falta o está viejo, pregunta a la plataforma por su
    /// dirección; si la dirección no cambió solo renueva la fecha, y si cambió baja la imagen nueva. Un usuario sin
    /// avatar, o un fallo, se recuerda unos minutos para no insistir. Si otra tarea ya está con el mismo usuario
    /// devuelve lo que haya guardado, sin esperar.
    pub async fn resolve(&self, key: &AvatarKey, now: Timestamp) -> Resolution {
        let stored = match self.store.load(key) {
            Ok(stored) => stored,
            Err(error) => {
                return Resolution {
                    avatar: None,
                    warning: Some(error.to_string()),
                    updated: false,
                };
            }
        };
        if stored.as_ref().is_some_and(|avatar| !avatar.is_stale(now)) {
            return Resolution::of(stored);
        }
        let Some(_claim) = self.begin(key, now) else {
            return Resolution::of(stored);
        };
        match self.refresh(key, stored.as_ref(), now).await {
            Ok(Some(avatar)) => {
                self.state().retry_at.remove(key);
                Resolution {
                    avatar: Some(avatar),
                    warning: None,
                    updated: true,
                }
            }
            Ok(None) => {
                self.retry_after(key, now, MISSING_RETRY_MS);
                Resolution {
                    warning: Some(format!(
                        "{:?} no dio una foto utilizable para el usuario {}",
                        key.platform(),
                        key.user_id()
                    )),
                    ..Resolution::of(stored)
                }
            }
            Err(warning) => {
                self.retry_after(key, now, FAILURE_RETRY_MS);
                Resolution {
                    avatar: stored,
                    warning: Some(warning),
                    updated: false,
                }
            }
        }
    }

    /// `Ok(None)` si el usuario no tiene avatar; `Err` con el motivo si algo falló.
    async fn refresh(
        &self,
        key: &AvatarKey,
        stored: Option<&StoredAvatar>,
        now: Timestamp,
    ) -> Result<Option<StoredAvatar>, String> {
        let directory = self
            .directory_for(key.platform())
            .ok_or_else(|| "no hay consulta de avatares para esa plataforma".to_owned())?;
        let asked = [key.user_id().to_owned()];
        let found = directory
            .lookup(&asked)
            .await
            .map_err(|error| error.to_string())?
            .into_iter()
            .find(|found| found.user_id == key.user_id());
        let Some(found) = found else {
            return Ok(None);
        };
        let avatar = match stored {
            // La imagen no cambió: basta con renovar la fecha.
            Some(old) if old.source_url() == found.url => {
                StoredAvatar::new(&found.url, old.format(), old.bytes().to_vec(), now)
                    .map_err(|error| error.to_string())?
            }
            _ => {
                let fetched = self
                    .fetcher
                    .fetch(key.platform(), &found.url)
                    .await
                    .map_err(|error| error.to_string())?;
                StoredAvatar::new(&found.url, fetched.format, fetched.bytes, now)
                    .map_err(|error| error.to_string())?
            }
        };
        self.store
            .save(key, &avatar)
            .map_err(|error| error.to_string())?;
        Ok(Some(avatar))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AVATAR_REFRESH_AFTER_MS, AvatarFetchError, AvatarFetchFuture, AvatarFormat,
        AvatarLookupError, AvatarLookupFuture, AvatarStoreError, AvatarUrl, FetchedAvatar,
    };
    use std::{
        future::Future,
        sync::atomic::{AtomicUsize, Ordering},
        task::{Context, Poll, Waker},
    };

    /// Ejecuta un futuro que no espera nada: todos los dobles contestan al instante.
    fn block_on<F: Future>(future: F) -> F::Output {
        let mut future = Box::pin(future);
        let mut context = Context::from_waker(Waker::noop());
        loop {
            if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
                return output;
            }
        }
    }

    #[derive(Default)]
    struct MemoryStore(Mutex<HashMap<AvatarKey, StoredAvatar>>);

    impl AvatarStore for MemoryStore {
        fn load(&self, key: &AvatarKey) -> Result<Option<StoredAvatar>, AvatarStoreError> {
            Ok(self.0.lock().unwrap().get(key).cloned())
        }

        fn save(&self, key: &AvatarKey, avatar: &StoredAvatar) -> Result<(), AvatarStoreError> {
            self.0.lock().unwrap().insert(key.clone(), avatar.clone());
            Ok(())
        }

        fn prune(&self, _cutoff: Timestamp) -> Result<usize, AvatarStoreError> {
            Ok(0)
        }
    }

    struct FakeDirectory {
        platform: Platform,
        /// Dirección que da para cada usuario; `Err` si debe fallar.
        urls: Mutex<Result<HashMap<String, String>, AvatarLookupError>>,
        calls: AtomicUsize,
    }

    impl FakeDirectory {
        fn with(platform: Platform, urls: &[(&str, &str)]) -> Arc<Self> {
            Arc::new(Self {
                platform,
                urls: Mutex::new(Ok(urls
                    .iter()
                    .map(|(id, url)| ((*id).to_owned(), (*url).to_owned()))
                    .collect())),
                calls: AtomicUsize::new(0),
            })
        }

        fn calls(&self) -> usize {
            self.calls.load(Ordering::Relaxed)
        }
    }

    impl AvatarDirectory for FakeDirectory {
        fn platform(&self) -> Platform {
            self.platform
        }

        fn lookup<'a>(&'a self, user_ids: &'a [String]) -> AvatarLookupFuture<'a> {
            self.calls.fetch_add(1, Ordering::Relaxed);
            let answer = self.urls.lock().unwrap().clone().map(|urls| {
                user_ids
                    .iter()
                    .filter_map(|id| {
                        urls.get(id).map(|url| AvatarUrl {
                            user_id: id.clone(),
                            url: url.clone(),
                        })
                    })
                    .collect()
            });
            Box::pin(async move { answer })
        }
    }

    struct FakeFetcher {
        outcome: Result<FetchedAvatar, AvatarFetchError>,
        urls: Mutex<Vec<String>>,
    }

    impl FakeFetcher {
        fn ok(bytes: &[u8]) -> Arc<Self> {
            Arc::new(Self {
                outcome: Ok(FetchedAvatar {
                    format: AvatarFormat::Png,
                    bytes: bytes.to_vec(),
                }),
                urls: Mutex::new(Vec::new()),
            })
        }

        fn failing(error: AvatarFetchError) -> Arc<Self> {
            Arc::new(Self {
                outcome: Err(error),
                urls: Mutex::new(Vec::new()),
            })
        }

        fn downloaded(&self) -> Vec<String> {
            self.urls.lock().unwrap().clone()
        }
    }

    impl AvatarFetcher for FakeFetcher {
        fn fetch<'a>(&'a self, _platform: Platform, url: &'a str) -> AvatarFetchFuture<'a> {
            self.urls.lock().unwrap().push(url.to_owned());
            let outcome = self.outcome.clone();
            Box::pin(async move { outcome })
        }
    }

    const URL_A: &str = "https://files.kick.com/images/a.png";
    const URL_B: &str = "https://files.kick.com/images/b.png";

    fn at(ms: i64) -> Timestamp {
        Timestamp::from_unix_ms(ms)
    }

    fn key() -> AvatarKey {
        AvatarKey::new(Platform::Kick, "7").unwrap()
    }

    fn avatar(url: &str, bytes: &[u8], fetched_at: i64) -> StoredAvatar {
        StoredAvatar::new(url, AvatarFormat::Png, bytes.to_vec(), at(fetched_at)).unwrap()
    }

    fn resolver(
        store: &Arc<MemoryStore>,
        directory: &Arc<FakeDirectory>,
        fetcher: &Arc<FakeFetcher>,
    ) -> AvatarResolver {
        AvatarResolver::new(
            store.clone(),
            vec![directory.clone() as Arc<dyn AvatarDirectory>],
            fetcher.clone(),
        )
    }

    #[test]
    fn con_un_avatar_reciente_no_pregunta_ni_descarga() {
        let store = Arc::new(MemoryStore::default());
        store.save(&key(), &avatar(URL_A, &[1], 1_000)).unwrap();
        let directory = FakeDirectory::with(Platform::Kick, &[("7", URL_A)]);
        let fetcher = FakeFetcher::ok(&[9]);
        let resolver = resolver(&store, &directory, &fetcher);

        let resolution = block_on(resolver.resolve(&key(), at(2_000)));

        assert_eq!(resolution.avatar, Some(avatar(URL_A, &[1], 1_000)));
        assert!(!resolution.updated);
        assert_eq!(directory.calls(), 0);
        assert!(fetcher.downloaded().is_empty());
    }

    #[test]
    fn sin_avatar_guardado_pregunta_descarga_y_guarda() {
        let store = Arc::new(MemoryStore::default());
        let directory = FakeDirectory::with(Platform::Kick, &[("7", URL_A)]);
        let fetcher = FakeFetcher::ok(&[1, 2, 3]);
        let resolver = resolver(&store, &directory, &fetcher);

        let resolution = block_on(resolver.resolve(&key(), at(5_000)));

        let expected = avatar(URL_A, &[1, 2, 3], 5_000);
        assert_eq!(resolution.avatar, Some(expected.clone()));
        assert!(resolution.updated);
        assert_eq!(resolution.warning, None);
        assert_eq!(fetcher.downloaded(), [URL_A]);
        assert_eq!(store.load(&key()).unwrap(), Some(expected));
    }

    #[test]
    fn un_avatar_viejo_con_la_misma_direccion_solo_renueva_la_fecha() {
        let store = Arc::new(MemoryStore::default());
        store.save(&key(), &avatar(URL_A, &[1], 0)).unwrap();
        let directory = FakeDirectory::with(Platform::Kick, &[("7", URL_A)]);
        let fetcher = FakeFetcher::ok(&[9]);
        let resolver = resolver(&store, &directory, &fetcher);
        let now = at(AVATAR_REFRESH_AFTER_MS);

        let resolution = block_on(resolver.resolve(&key(), now));

        assert_eq!(
            resolution.avatar,
            Some(avatar(URL_A, &[1], now.as_unix_ms()))
        );
        assert!(resolution.updated);
        assert!(fetcher.downloaded().is_empty(), "no se vuelve a descargar");
        assert_eq!(directory.calls(), 1);
    }

    #[test]
    fn un_avatar_viejo_con_otra_direccion_baja_la_imagen_nueva() {
        let store = Arc::new(MemoryStore::default());
        store.save(&key(), &avatar(URL_A, &[1], 0)).unwrap();
        let directory = FakeDirectory::with(Platform::Kick, &[("7", URL_B)]);
        let fetcher = FakeFetcher::ok(&[2, 2]);
        let resolver = resolver(&store, &directory, &fetcher);
        let now = at(AVATAR_REFRESH_AFTER_MS + 1);

        let resolution = block_on(resolver.resolve(&key(), now));

        assert_eq!(
            resolution.avatar,
            Some(avatar(URL_B, &[2, 2], now.as_unix_ms()))
        );
        assert_eq!(fetcher.downloaded(), [URL_B]);
    }

    #[test]
    fn un_usuario_sin_avatar_se_deja_en_paz_diez_minutos() {
        let store = Arc::new(MemoryStore::default());
        let directory = FakeDirectory::with(Platform::Kick, &[]);
        let fetcher = FakeFetcher::ok(&[1]);
        let resolver = resolver(&store, &directory, &fetcher);

        let first = block_on(resolver.resolve(&key(), at(0)));
        assert_eq!(first.avatar, None);
        assert!(
            first.warning.is_some_and(|text| text.contains('7')),
            "deja dicho de quién no hay foto"
        );
        block_on(resolver.resolve(&key(), at(MISSING_RETRY_MS - 1)));
        assert_eq!(
            directory.calls(),
            1,
            "dentro de la espera no vuelve a preguntar"
        );
        block_on(resolver.resolve(&key(), at(MISSING_RETRY_MS)));
        assert_eq!(directory.calls(), 2);
    }

    #[test]
    fn si_falla_la_consulta_devuelve_lo_guardado_con_el_motivo_y_espera_dos_minutos() {
        let store = Arc::new(MemoryStore::default());
        let old = avatar(URL_A, &[1], 0);
        store.save(&key(), &old).unwrap();
        let directory = FakeDirectory::with(Platform::Kick, &[]);
        *directory.urls.lock().unwrap() = Err(AvatarLookupError::Failed("caído".to_owned()));
        let fetcher = FakeFetcher::ok(&[9]);
        let resolver = resolver(&store, &directory, &fetcher);
        let now = at(AVATAR_REFRESH_AFTER_MS);

        let resolution = block_on(resolver.resolve(&key(), now));

        assert_eq!(resolution.avatar, Some(old));
        assert!(!resolution.updated);
        assert!(
            resolution
                .warning
                .is_some_and(|text| text.contains("caído"))
        );
        block_on(resolver.resolve(&key(), at(now.as_unix_ms() + FAILURE_RETRY_MS - 1)));
        assert_eq!(directory.calls(), 1);
        block_on(resolver.resolve(&key(), at(now.as_unix_ms() + FAILURE_RETRY_MS)));
        assert_eq!(directory.calls(), 2);
    }

    #[test]
    fn si_falla_la_descarga_no_guarda_nada() {
        let store = Arc::new(MemoryStore::default());
        let directory = FakeDirectory::with(Platform::Kick, &[("7", URL_A)]);
        let fetcher = FakeFetcher::failing(AvatarFetchError::Rejected(404));
        let resolver = resolver(&store, &directory, &fetcher);

        let resolution = block_on(resolver.resolve(&key(), at(0)));

        assert_eq!(resolution.avatar, None);
        assert!(resolution.warning.is_some_and(|text| text.contains("404")));
        assert_eq!(store.load(&key()).unwrap(), None);
    }

    #[test]
    fn sin_consulta_para_la_plataforma_avisa_en_lugar_de_preguntar_a_otra() {
        let store = Arc::new(MemoryStore::default());
        let twitch = FakeDirectory::with(Platform::Twitch, &[("7", URL_A)]);
        let fetcher = FakeFetcher::ok(&[1]);
        let resolver = resolver(&store, &twitch, &fetcher);

        let resolution = block_on(resolver.resolve(&key(), at(0)));

        assert_eq!(resolution.avatar, None);
        assert!(resolution.warning.is_some());
        assert_eq!(twitch.calls(), 0);
        assert!(fetcher.downloaded().is_empty());
    }

    #[test]
    fn registrar_una_consulta_nueva_sustituye_a_la_de_su_plataforma() {
        let store = Arc::new(MemoryStore::default());
        let old = FakeDirectory::with(Platform::Kick, &[]);
        let new = FakeDirectory::with(Platform::Kick, &[("7", URL_A)]);
        let fetcher = FakeFetcher::ok(&[1]);
        let resolver = resolver(&store, &old, &fetcher);
        resolver.add_directory(new.clone());

        let resolution = block_on(resolver.resolve(&key(), at(0)));

        assert!(resolution.avatar.is_some());
        assert_eq!(old.calls(), 0);
        assert_eq!(new.calls(), 1);
    }

    #[test]
    fn un_usuario_en_curso_no_se_reserva_dos_veces_y_se_suelta_al_terminar() {
        let store = Arc::new(MemoryStore::default());
        let directory = FakeDirectory::with(Platform::Kick, &[]);
        let fetcher = FakeFetcher::ok(&[1]);
        let resolver = resolver(&store, &directory, &fetcher);
        let key = key();

        let claim = resolver.begin(&key, at(0)).expect("libre");
        assert!(resolver.begin(&key, at(0)).is_none());
        drop(claim);
        assert!(resolver.begin(&key, at(0)).is_some());
    }
}
