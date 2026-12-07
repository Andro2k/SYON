//! Identidad propia en Kick (diseño 007): el id del usuario que autorizó la sesión, necesario para
//! saber si un chat lo escribió la propia cuenta.

use crate::{api::KickApi, error::ApiError, session::TokenManager};
use std::{
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
use syon_app::Backoff;
use tokio::{runtime::Handle, task::JoinHandle, time};

/// Intentos de identificar la cuenta antes de rendirse.
const MAX_ATTEMPTS: u32 = 5;

/// Id del usuario que autorizó la sesión de Kick. Es una celda compartida: el conector la lee en cada
/// publicación y quien resuelve la identidad la rellena cuando la tiene, así que el conector no tiene
/// que esperar a la sesión para arrancar. Mientras esté vacía, la autoría propia es desconocida.
///
/// Cada resolución lleva un número de generación: empezar una nueva (por ejemplo, al iniciar sesión con otra
/// cuenta con la aplicación en marcha) vacía la celda e invalida a las anteriores, de modo que una que llegue
/// tarde con el id de la cuenta antigua no pisa el de la nueva.
///
/// Clonarla comparte la celda. Dos celdas son iguales si guardan el mismo valor en este momento.
#[derive(Debug, Clone, Default)]
pub struct OwnUserId(Arc<Shared>);

/// Estado compartido de la celda. La lectura no toma el cerrojo (el conector la hace en cada chat); el
/// cerrojo serializa las escrituras de las resoluciones, que son raras.
#[derive(Debug, Default)]
struct Shared {
    id: AtomicU64,
    /// Generación de la resolución vigente.
    generation: Mutex<u64>,
}

impl OwnUserId {
    /// Celda con la identidad desconocida.
    pub fn new() -> Self {
        Self::default()
    }

    /// El id guardado, o `None` mientras no se conozca.
    pub fn get(&self) -> Option<u64> {
        match self.0.id.load(Ordering::Acquire) {
            0 => None,
            id => Some(id),
        }
    }

    /// Guarda el id sin mirar la generación. Los ids de Kick son positivos, así que `0` deja la identidad
    /// desconocida.
    pub fn set(&self, id: u64) {
        self.0.id.store(id, Ordering::Release);
    }

    /// Empieza una resolución: deja la identidad desconocida, invalida las anteriores y devuelve la
    /// generación de la nueva.
    fn begin_resolution(&self) -> u64 {
        let mut generation = self.lock_generation();
        *generation += 1;
        self.0.id.store(0, Ordering::Release);
        *generation
    }

    /// `true` si `generation` sigue siendo la resolución vigente.
    fn is_current(&self, generation: u64) -> bool {
        *self.lock_generation() == generation
    }

    /// Guarda `id` solo si `generation` sigue vigente; devuelve si lo guardó.
    fn resolve(&self, generation: u64, id: u64) -> bool {
        let current = self.lock_generation();
        if *current != generation {
            return false;
        }
        self.0.id.store(id, Ordering::Release);
        true
    }

    fn lock_generation(&self) -> std::sync::MutexGuard<'_, u64> {
        self.0
            .generation
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl PartialEq for OwnUserId {
    fn eq(&self, other: &Self) -> bool {
        self.get() == other.get()
    }
}

impl Eq for OwnUserId {}

/// Resuelve en segundo plano el id de la cuenta de la sesión y lo guarda en `own`.
///
/// Al empezar deja `own` desconocida e invalida cualquier resolución anterior sobre la misma celda, así que
/// sirve también para volver a identificar la cuenta tras iniciar sesión con otra: mientras la nueva no
/// responde, los chats de Kick no disparan automatización en lugar de atribuirse a la cuenta antigua. La tarea
/// devuelta puede abortarse; la anterior que siga viva descarta su resultado por sí sola.
///
/// Reintenta con espera creciente hasta 5 veces los fallos pasajeros (red, 5xx, límite de ritmo); uno sin
/// remedio (un 403, que suele ser que la sesión no tiene el permiso `user:read`, o un 401 tras renovar el
/// token) corta al instante. Si no lo consigue deja un aviso y la identidad desconocida, de modo que los
/// chats de Kick no disparan automatización. No registra tokens.
pub fn resolve_own_user_id(
    handle: &Handle,
    tokens: Arc<TokenManager>,
    own: OwnUserId,
) -> Result<JoinHandle<()>, ApiError> {
    // Antes de construir el cliente: si falla, la identidad antigua tampoco debe quedar vigente.
    let generation = own.begin_resolution();
    let api = KickApi::new()?;
    Ok(handle.spawn(run(api, tokens, own, generation, 1)))
}

async fn run(
    api: KickApi,
    tokens: Arc<TokenManager>,
    own: OwnUserId,
    generation: u64,
    delay_divisor: u32,
) {
    let mut backoff = Backoff::new();
    loop {
        let outcome = try_once(&api, &tokens).await;
        if !own.is_current(generation) {
            log::debug!(
                "kick: se descartó la identificación de una cuenta que ya no es la de la sesión"
            );
            return;
        }
        match outcome {
            Ok(id) => {
                if own.resolve(generation, id) {
                    log::info!("kick: cuenta de la sesión identificada");
                }
                return;
            }
            Err(failure) if failure.permanent => {
                log::warn!(
                    "kick: no se pudo identificar la cuenta de la sesión ({}); inicia sesión de nuevo \
                     concediendo el permiso user:read. Los comandos de Kick no responderán hasta entonces",
                    failure.detail
                );
                return;
            }
            Err(Failure { detail, .. }) if backoff.attempt() + 1 >= MAX_ATTEMPTS => {
                log::warn!(
                    "kick: no se pudo identificar la cuenta de la sesión ({detail}); los comandos de Kick no responderán hasta reiniciar"
                );
                return;
            }
            Err(Failure { detail, .. }) => {
                log::debug!("kick: reintentando identificar la cuenta de la sesión: {detail}");
                let delay: Duration = backoff.next_delay_jittered(rand::random()) / delay_divisor;
                time::sleep(delay).await;
            }
        }
    }
}

/// Fallo de un intento de identificar la cuenta.
struct Failure {
    detail: String,
    /// `true` si repetir la consulta no puede cambiar el resultado.
    permanent: bool,
}

impl Failure {
    fn from_api(error: &ApiError) -> Self {
        Self {
            detail: error.to_string(),
            permanent: matches!(
                error,
                ApiError::Unauthorized | ApiError::Rejected { status: 403, .. }
            ),
        }
    }

    fn transient(error: impl ToString) -> Self {
        Self {
            detail: error.to_string(),
            permanent: false,
        }
    }
}

/// Un intento: con un 401 renueva el token una vez y vuelve a preguntar.
async fn try_once(api: &KickApi, tokens: &TokenManager) -> Result<u64, Failure> {
    let token = tokens.access_token().await.map_err(Failure::transient)?;
    match api.current_user_id(&token).await {
        Ok(id) => Ok(id),
        Err(ApiError::Unauthorized) => {
            let token = tokens.force_refresh().await.map_err(Failure::transient)?;
            api.current_user_id(&token)
                .await
                .map_err(|error| Failure::from_api(&error))
        }
        Err(error) => Err(Failure::from_api(&error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{fake_server, restored_tokens};

    const USERS: &str = r#"{"data":[{"user_id":123,"name":"ana"}]}"#;
    const REFRESHED: &str = r#"{"access_token":"tok-nuevo","refresh_token":"rt-1","expires_in":3600,"scope":"user:read channel:read chat:write channel:rewards:read"}"#;

    async fn resolve(responses: Vec<(u16, &'static str)>) -> (OwnUserId, Vec<String>) {
        let server = fake_server(responses).await;
        let api = KickApi::for_tests(&server.url());
        let tokens = restored_tokens(&server.url(), "tok-viejo").await;
        let own = OwnUserId::new();
        let generation = own.begin_resolution();
        run(api, tokens, own.clone(), generation, 1000).await;
        (own, server.requests())
    }

    #[tokio::test]
    async fn identifica_la_cuenta_a_la_primera() {
        let (own, requests) = resolve(vec![(200, USERS)]).await;
        assert_eq!(own.get(), Some(123));
        assert_eq!(requests.len(), 1);
        assert!(requests[0].starts_with("GET /users "));
    }

    #[tokio::test]
    async fn con_un_401_renueva_el_token_una_vez_y_vuelve_a_preguntar() {
        let (own, requests) = resolve(vec![(401, "{}"), (200, REFRESHED), (200, USERS)]).await;
        assert_eq!(own.get(), Some(123));
        assert_eq!(requests.len(), 3);
        assert!(requests[1].starts_with("POST /oauth/token "));
        assert!(
            requests[2]
                .to_ascii_lowercase()
                .contains("authorization: bearer tok-nuevo")
        );
    }

    #[tokio::test]
    async fn reintenta_tras_un_fallo_pasajero() {
        let (own, requests) = resolve(vec![(500, "{}"), (200, USERS)]).await;
        assert_eq!(own.get(), Some(123));
        assert_eq!(requests.len(), 2);
    }

    #[tokio::test]
    async fn tras_cinco_fallos_se_rinde_y_deja_la_identidad_desconocida() {
        let (own, requests) = resolve(vec![(500, "{}"); 5]).await;
        assert_eq!(own.get(), None);
        assert_eq!(requests.len(), 5);
    }

    #[tokio::test]
    async fn un_403_no_se_reintenta() {
        let (own, requests) = resolve(vec![(403, "{}"), (200, USERS)]).await;
        assert_eq!(own.get(), None);
        assert_eq!(requests.len(), 1);
    }

    #[tokio::test]
    async fn un_401_tras_renovar_el_token_no_se_reintenta() {
        let (own, requests) = resolve(vec![
            (401, "{}"),
            (200, REFRESHED),
            (401, "{}"),
            (200, USERS),
        ])
        .await;
        assert_eq!(own.get(), None);
        assert_eq!(requests.len(), 3);
    }

    #[tokio::test]
    async fn un_cuerpo_sin_user_id_cuenta_como_fallo() {
        let (own, requests) = resolve(vec![(200, r#"{"data":[]}"#), (200, USERS)]).await;
        assert_eq!(own.get(), Some(123));
        assert_eq!(requests.len(), 2);
    }

    #[tokio::test]
    async fn una_resolucion_obsoleta_no_pisa_la_identidad_de_la_cuenta_nueva() {
        let server = fake_server(vec![(200, USERS)]).await;
        let api = KickApi::for_tests(&server.url());
        let tokens = restored_tokens(&server.url(), "tok-viejo").await;
        let own = OwnUserId::new();
        let old = own.begin_resolution();
        // Se inicia sesión con otra cuenta antes de que la primera resolución termine.
        let new = own.begin_resolution();
        run(api, tokens, own.clone(), old, 1000).await;
        assert_eq!(
            own.get(),
            None,
            "la cuenta antigua no debe quedar como propia"
        );
        assert!(own.resolve(new, 456));
        assert_eq!(own.get(), Some(456));
    }

    #[test]
    fn empezar_otra_resolucion_vacia_la_celda_e_invalida_a_la_anterior() {
        let own = OwnUserId::new();
        let first = own.begin_resolution();
        assert!(own.resolve(first, 10));
        assert_eq!(own.get(), Some(10));

        let second = own.begin_resolution();
        assert_eq!(own.get(), None, "la cuenta nueva empieza sin identificar");
        assert!(!own.is_current(first));
        assert!(!own.resolve(first, 10), "la resolución antigua llega tarde");
        assert_eq!(own.get(), None);
        assert!(own.resolve(second, 20));
        assert_eq!(own.get(), Some(20));
    }

    #[test]
    fn empieza_desconocida_y_las_copias_comparten_el_valor() {
        let own = OwnUserId::new();
        let copy = own.clone();
        assert_eq!(own.get(), None);
        copy.set(42);
        assert_eq!(own.get(), Some(42));
        assert_eq!(own, copy);
    }

    #[test]
    fn cero_deja_la_identidad_desconocida() {
        let own = OwnUserId::new();
        own.set(7);
        own.set(0);
        assert_eq!(own.get(), None);
        assert_eq!(own, OwnUserId::new());
    }
}
