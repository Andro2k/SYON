//! Sesión de Kick del engine: lo que depende de la cuenta que inició sesión (el emisor de chat, el catálogo de
//! recompensas y la identidad propia) se enlaza junto a una sesión. Se hace al arrancar y, con la aplicación en
//! marcha, cada vez que se inicia sesión de nuevo, para que una cuenta distinta no deje atrás el id, el emisor ni
//! los tokens de la anterior (diseño 007, P11).

use crate::{chat::SenderRegistry, reward_catalog::RewardCatalogs};
use std::sync::{Arc, Mutex, PoisonError};
use syon_domain::Platform;
use syon_platform_kick as kick;
use tokio::{runtime::Handle, task::JoinHandle};

/// Lanza en segundo plano la identificación de la cuenta de una sesión sobre la celda dada. En producción es
/// [`kick::resolve_own_user_id`]; las pruebas ponen una que no sale a la red.
type IdentityResolver = Arc<
    dyn Fn(
            &Handle,
            Arc<kick::TokenManager>,
            kick::OwnUserId,
        ) -> Result<JoinHandle<()>, kick::ApiError>
        + Send
        + Sync,
>;

/// El canal de Kick que el engine conectó y la identidad de la cuenta que lo atiende. Existe mientras el
/// conector de Kick esté registrado; los servicios que dependen de la sesión se enlazan con [`KickSession::bind`].
pub(crate) struct KickSession {
    slug: String,
    own_user_id: kick::OwnUserId,
    resolver: IdentityResolver,
    /// La última identificación lanzada: se aborta al enlazar otra sesión para que no siga con los tokens de la
    /// cuenta anterior (podría renovarlos y guardarlos encima de los de la nueva).
    resolution: Mutex<Option<JoinHandle<()>>>,
}

impl KickSession {
    /// Sesión del canal `slug`; `own_user_id` es la celda que lee el conector de Kick en cada chat.
    pub(crate) fn new(slug: String, own_user_id: kick::OwnUserId) -> Self {
        Self::with_resolver(slug, own_user_id, Arc::new(kick::resolve_own_user_id))
    }

    fn with_resolver(
        slug: String,
        own_user_id: kick::OwnUserId,
        resolver: IdentityResolver,
    ) -> Self {
        Self {
            slug,
            own_user_id,
            resolver,
            resolution: Mutex::new(None),
        }
    }

    /// Id de la cuenta de la sesión, o `None` mientras no se conozca (sin sesión, identificándose o si falló).
    pub(crate) fn own_user_id(&self) -> Option<u64> {
        self.own_user_id.get()
    }

    /// Enlaza `tokens` como la sesión de Kick: vuelve a identificar la cuenta (la identidad queda desconocida
    /// hasta que responda, y una identificación anterior se aborta y no puede pisarla), y registra con esos
    /// tokens el catálogo de recompensas y el emisor de chat, sustituyendo a los de la sesión anterior.
    ///
    /// No bloquea: la identificación corre en el runtime de `handle`.
    pub(crate) fn bind(
        &self,
        tokens: Arc<kick::TokenManager>,
        handle: &Handle,
        chat: &SenderRegistry,
        catalogs: &RewardCatalogs,
    ) {
        self.identify(Arc::clone(&tokens), handle);
        match kick::KickRewardCatalog::new(Arc::clone(&tokens)) {
            Ok(catalog) => catalogs.add(Arc::new(catalog)),
            Err(error) => log::warn!("engine: no se pudo preparar el catálogo de Kick: {error}"),
        }
        match kick::KickChatSender::new(tokens, self.slug.clone()) {
            Ok(sender) => chat.add_sender(Arc::new(sender)),
            Err(error) => {
                log::warn!("engine: no se pudo preparar el emisor de Kick: {error}");
                // Sin esto seguiría enviando el emisor de la sesión anterior, como otra cuenta.
                chat.clear_sender(Platform::Kick);
            }
        }
    }

    fn identify(&self, tokens: Arc<kick::TokenManager>, handle: &Handle) {
        let mut resolution = self
            .resolution
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(previous) = resolution.take() {
            previous.abort();
        }
        match (self.resolver)(handle, tokens, self.own_user_id.clone()) {
            Ok(task) => *resolution = Some(task),
            Err(error) => log::warn!("engine: no se pudo preparar la identidad de Kick: {error}"),
        }
    }
}

impl Drop for KickSession {
    /// La identificación en curso tiene los tokens de la cuenta: no debe sobrevivir a la sesión.
    fn drop(&mut self) {
        let resolution = self
            .resolution
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(task) = resolution.take() {
            task.abort();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        env, fs,
        sync::atomic::{AtomicUsize, Ordering},
        time::{Duration, Instant, SystemTime, UNIX_EPOCH},
    };
    use syon_app::{CredentialStore, Credentials};
    use syon_domain::Timestamp;
    use syon_storage_credentials::TomlCredentialStore;
    use tokio::runtime::{Builder, Runtime};

    /// Milisegundos de un año: la sesión de la prueba no vence mientras corre.
    const YEAR_MS: i64 = 365 * 24 * 60 * 60 * 1000;

    /// Cuenta cuántas veces se destruye (una tarea abortada destruye su futuro).
    struct DropCounter(Arc<AtomicUsize>);

    impl Drop for DropCounter {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    /// Lo que las identificaciones falsas anotan: los tokens que recibieron y cuántas se abortaron.
    #[derive(Default)]
    struct Seen {
        tokens: Mutex<Vec<Arc<kick::TokenManager>>>,
        aborted: Arc<AtomicUsize>,
    }

    fn runtime() -> Runtime {
        Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap()
    }

    /// Identificación falsa: anota los tokens, deja la celda desconocida como la real y no termina nunca.
    fn pending_resolver(seen: &Arc<Seen>) -> IdentityResolver {
        let seen = Arc::clone(seen);
        Arc::new(
            move |handle: &Handle, tokens: Arc<kick::TokenManager>, own: kick::OwnUserId| {
                own.set(0);
                seen.tokens.lock().unwrap().push(tokens);
                let guard = DropCounter(Arc::clone(&seen.aborted));
                Ok(handle.spawn(async move {
                    let _guard = guard;
                    std::future::pending::<()>().await;
                }))
            },
        )
    }

    /// Sesión recuperada del archivo con `access_token`, sin pedir nada a la red.
    fn restored(
        runtime: &Runtime,
        file: &std::path::Path,
        access_token: &str,
    ) -> Arc<kick::TokenManager> {
        let store = Arc::new(TomlCredentialStore::new(file.to_path_buf()));
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        store
            .save(
                Platform::Kick,
                &Credentials {
                    access_token: access_token.to_owned(),
                    refresh_token: Some("renovacion".to_owned()),
                    expires_at: Some(Timestamp::from_unix_ms(now_ms + YEAR_MS)),
                    scopes: kick::DEFAULT_SCOPES
                        .iter()
                        .map(|s| (*s).to_owned())
                        .collect(),
                },
            )
            .unwrap();
        let tokens = runtime.block_on(async {
            let oauth = kick::OAuthClient::new(kick::KickAppConfig::new("cid", "secreto")).unwrap();
            kick::TokenManager::try_restore(oauth, store).await
        });
        match tokens {
            Ok(Some((tokens, _source))) => Arc::new(tokens),
            _ => panic!("la sesión guardada debía recuperarse sin red"),
        }
    }

    fn temp_file(name: &str) -> std::path::PathBuf {
        let dir = env::temp_dir().join(format!("syon-kick-session-{}-{name}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir.join("credentials.toml")
    }

    fn wait_until(what: &str, mut condition: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !condition() {
            assert!(Instant::now() < deadline, "no ocurrió a tiempo: {what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn enlazar_otra_sesion_vuelve_a_identificar_y_cambia_emisor_y_catalogo() {
        let runtime = runtime();
        let file = temp_file("otra-cuenta");
        let own = kick::OwnUserId::new();
        let seen = Arc::new(Seen::default());
        let session =
            KickSession::with_resolver("canal".to_owned(), own.clone(), pending_resolver(&seen));
        let chat = SenderRegistry::default();
        let catalogs = RewardCatalogs::default();

        // Cuenta A: se enlaza y la identificación termina con su id.
        session.bind(
            restored(&runtime, &file, "token-de-A"),
            runtime.handle(),
            &chat,
            &catalogs,
        );
        own.set(111);
        assert_eq!(session.own_user_id(), Some(111));
        assert_eq!(chat.platforms(), [Platform::Kick]);
        let catalog_of_a = catalogs
            .get(Platform::Kick)
            .expect("catálogo de la cuenta A");

        // Se inicia sesión con la cuenta B con la aplicación en marcha.
        session.bind(
            restored(&runtime, &file, "token-de-B"),
            runtime.handle(),
            &chat,
            &catalogs,
        );

        assert_eq!(
            session.own_user_id(),
            None,
            "la cuenta B no hereda el id de la A mientras se identifica"
        );
        let used = seen.tokens.lock().unwrap().clone();
        assert_eq!(used.len(), 2, "cada enlace lanza su identificación");
        let access =
            |tokens: &Arc<kick::TokenManager>| runtime.block_on(tokens.access_token()).unwrap();
        assert_eq!(access(&used[0]), "token-de-A");
        assert_eq!(
            access(&used[1]),
            "token-de-B",
            "se identifica con la sesión nueva"
        );
        wait_until("la identificación de la cuenta A se aborta", || {
            seen.aborted.load(Ordering::SeqCst) == 1
        });
        assert_eq!(
            chat.platforms(),
            [Platform::Kick],
            "un solo emisor, el de la sesión nueva"
        );
        let catalog_of_b = catalogs
            .get(Platform::Kick)
            .expect("catálogo de la cuenta B");
        assert!(
            !Arc::ptr_eq(&catalog_of_a, &catalog_of_b),
            "el catálogo pasa a la sesión nueva"
        );
        let _ = fs::remove_dir_all(file.parent().unwrap());
    }

    #[test]
    fn el_primer_enlace_tras_arrancar_sin_sesion_registra_el_emisor() {
        let runtime = runtime();
        let file = temp_file("sin-sesion");
        let seen = Arc::new(Seen::default());
        let session = KickSession::with_resolver(
            "canal".to_owned(),
            kick::OwnUserId::new(),
            pending_resolver(&seen),
        );
        let chat = SenderRegistry::default();
        chat.mark_logged_out(Platform::Kick);
        let catalogs = RewardCatalogs::default();

        session.bind(
            restored(&runtime, &file, "token"),
            runtime.handle(),
            &chat,
            &catalogs,
        );

        assert_eq!(chat.platforms(), [Platform::Kick]);
        assert!(catalogs.get(Platform::Kick).is_some());
        assert_eq!(seen.tokens.lock().unwrap().len(), 1);
        let _ = fs::remove_dir_all(file.parent().unwrap());
    }

    #[test]
    fn si_no_se_puede_preparar_la_identidad_el_emisor_y_el_catalogo_se_registran() {
        let runtime = runtime();
        let file = temp_file("sin-identidad");
        let failing: IdentityResolver = Arc::new(
            |_: &Handle, _: Arc<kick::TokenManager>, _: kick::OwnUserId| {
                Err(kick::ApiError::Network("sin red".to_owned()))
            },
        );
        let session =
            KickSession::with_resolver("canal".to_owned(), kick::OwnUserId::new(), failing);
        let chat = SenderRegistry::default();
        let catalogs = RewardCatalogs::default();

        session.bind(
            restored(&runtime, &file, "token"),
            runtime.handle(),
            &chat,
            &catalogs,
        );

        assert_eq!(session.own_user_id(), None);
        assert_eq!(chat.platforms(), [Platform::Kick]);
        assert!(catalogs.get(Platform::Kick).is_some());
        let _ = fs::remove_dir_all(file.parent().unwrap());
    }
}
