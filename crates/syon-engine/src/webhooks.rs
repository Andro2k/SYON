//! Los webhooks salientes del engine (diseño 014, sección 7): un consumidor del bus que traduce
//! cada evento y lo entrega a los destinos que lo pidieron, con cola acotada y reintentos.
//!
//! El bus nunca espera a este consumidor: lee de su propia cola. Cada destino activo tiene su
//! propia tarea, así que hay **una entrega en vuelo por destino** y un destino lento o caído no
//! retrasa a los demás. Una tarea entrega sus trabajos en orden y reintenta el primero antes de
//! pasar al siguiente, de modo que un fallo pausa solo a ese destino.
//!
//! Qué entra en la cola lo decide un tope común de pendientes (en cola o esperando un reintento):
//! los efímeros se descartan al 80 % y los críticos al 100 %. No hay cola en disco: lo pendiente
//! al cerrar se pierde y se anota cuántos eran.

use crate::{
    EventBus,
    webhook_events::{new_event_id, translate},
};
use std::{
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};
use syon_app::{
    DeliveryResponse, WebhookEndpoint, WebhookEndpointStore, WebhookEvent, WebhookLane,
    WebhookSender,
};
use syon_domain::Event;
use tokio::{runtime::Handle, sync::mpsc, task::JoinHandle};

/// Capacidad de la cola de eventos de este consumidor.
const QUEUE_CAPACITY: usize = 256;
/// Tope común de trabajos pendientes: en cola o esperando un reintento.
const MAX_PENDING: usize = 1000;
/// A partir de aquí no entran los efímeros (el 80 % del tope).
const EPHEMERAL_LIMIT: usize = MAX_PENDING * 80 / 100;
/// Intentos por entrega: la entrega original y tres reintentos.
const MAX_ATTEMPTS: u32 = 4;
/// Espera máxima entre intentos, también para un `Retry-After`.
const MAX_DELAY: Duration = Duration::from_secs(30);
/// Cuánto se espera al cerrar a lo que está en vuelo.
const SHUTDOWN_GRACE: Duration = Duration::from_millis(1500);
/// Cada cuántos efímeros descartados se avisa en el registro.
const EPHEMERAL_WARN_EVERY: u64 = 100;

/// Espera antes del siguiente intento: el `Retry-After` del destino con tope de [`MAX_DELAY`] o, sin
/// él, un valor aleatorio entre cero y `min(30 s, 2^fallos)` (`jitter` va de 0 a 1).
pub(crate) fn retry_delay(failures: u32, retry_after: Option<Duration>, jitter: f64) -> Duration {
    if let Some(wait) = retry_after {
        return wait.min(MAX_DELAY);
    }
    let ceiling = Duration::from_secs(1_u64 << failures.min(5)).min(MAX_DELAY);
    ceiling.mul_f64(jitter.clamp(0.0, 1.0))
}

/// Lee los destinos del almacén para arrancar el servicio. Nunca falla hacia fuera: si el almacén
/// no se puede leer arranca sin destinos y lo avisa, sin escribir nada, de modo que un archivo
/// ilegible no se pierde.
pub(crate) fn load_endpoints(store: &dyn WebhookEndpointStore) -> Vec<WebhookEndpoint> {
    match store.load() {
        Ok(endpoints) => {
            let active = endpoints.iter().filter(|e| e.enabled).count();
            log::info!(
                "webhooks: {} destinos cargados, {active} activos",
                endpoints.len()
            );
            endpoints
        }
        Err(error) => {
            log::warn!("webhooks: no se pudieron cargar, se arranca sin destinos: {error}");
            Vec::new()
        }
    }
}

/// Qué lleva el servicio desde que arrancó.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WebhookStats {
    /// Trabajos en cola o esperando un reintento ahora mismo.
    pub pending: usize,
    /// Entregas que el destino aceptó (2xx).
    pub delivered: u64,
    /// Entregas que se dieron por perdidas: rechazadas o sin éxito tras los intentos.
    pub failed: u64,
    /// Trabajos que no entraron porque la cola estaba llena.
    pub dropped: u64,
}

/// Cómo salió un envío de prueba (`WebhookEventType::Test`) a un destino. Nunca lleva la dirección, el secreto
/// ni el cuerpo de la respuesta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebhookTestReport {
    /// `true` si el destino respondió con un 2xx.
    pub ok: bool,
    /// Estado HTTP, o `0` si no hubo respuesta.
    pub status: u16,
    /// Milisegundos que tardó el intento.
    pub millis: u128,
    /// Qué falló, sin datos sensibles; `None` si hubo respuesta.
    pub detail: Option<String>,
}

impl WebhookTestReport {
    /// Una prueba que no llegó a enviarse (no se pudo crear el cliente HTTP).
    pub(crate) fn not_sent(detail: String) -> Self {
        Self {
            ok: false,
            status: 0,
            millis: 0,
            detail: Some(detail),
        }
    }
}

/// Envía un evento `test` a `endpoint` una sola vez. No pasa por la cola y funciona aunque el destino esté
/// desactivado.
pub(crate) async fn send_test(
    sender: &dyn WebhookSender,
    endpoint: &WebhookEndpoint,
) -> WebhookTestReport {
    let started = Instant::now();
    let event = crate::webhook_events::webhook_test_event();
    let response = sender.send(endpoint, &event).await;
    WebhookTestReport {
        ok: response.is_success(),
        status: response.status,
        millis: started.elapsed().as_millis(),
        detail: response.detail,
    }
}

#[derive(Default)]
struct Counters {
    delivered: AtomicU64,
    failed: AtomicU64,
    dropped_ephemeral: AtomicU64,
    dropped_critical: AtomicU64,
}

/// Estado compartido por el despachador y las tareas de los destinos.
struct Shared {
    sender: Arc<dyn WebhookSender>,
    jitter: Box<dyn Fn() -> f64 + Send + Sync>,
    pending: AtomicUsize,
    in_flight: AtomicUsize,
    closing: AtomicBool,
    counters: Counters,
}

impl Shared {
    /// Reserva un sitio en la cola para un trabajo del carril dado. Los efímeros solo caben por
    /// debajo del 80 % del tope.
    fn admit(&self, lane: WebhookLane) -> bool {
        let limit = match lane {
            WebhookLane::Critical => MAX_PENDING,
            WebhookLane::Ephemeral => EPHEMERAL_LIMIT,
        };
        self.pending
            .try_update(Ordering::AcqRel, Ordering::Acquire, |pending| {
                (pending < limit).then_some(pending + 1)
            })
            .is_ok()
    }

    fn release(&self) {
        self.pending.fetch_sub(1, Ordering::AcqRel);
    }

    fn note_dropped(&self, lane: WebhookLane) {
        match lane {
            WebhookLane::Ephemeral => {
                let total = self
                    .counters
                    .dropped_ephemeral
                    .fetch_add(1, Ordering::Relaxed)
                    + 1;
                if total == 1 || total.is_multiple_of(EPHEMERAL_WARN_EVERY) {
                    log::warn!(
                        "webhooks: la cola está llena; lleva {total} eventos efímeros descartados"
                    );
                }
            }
            WebhookLane::Critical => {
                let total = self
                    .counters
                    .dropped_critical
                    .fetch_add(1, Ordering::Relaxed)
                    + 1;
                log::warn!(
                    "webhooks: la cola está llena; se descartó un evento crítico ({total} en total)"
                );
            }
        }
    }
}

/// Cuenta una entrega en vuelo mientras exista; se descuenta aunque la tarea se cancele.
struct InFlight<'a>(&'a AtomicUsize);

impl<'a> InFlight<'a> {
    fn new(counter: &'a AtomicUsize) -> Self {
        counter.fetch_add(1, Ordering::AcqRel);
        Self(counter)
    }
}

impl Drop for InFlight<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Texto de un fallo para el registro: el estado o el motivo, nunca la dirección ni el cuerpo.
fn describe(response: &DeliveryResponse) -> String {
    match (&response.detail, response.status) {
        (Some(detail), _) => detail.clone(),
        (None, status) => format!("estado {status}"),
    }
}

/// Entrega un trabajo, reintentando mientras convenga.
async fn deliver(shared: &Shared, endpoint: &WebhookEndpoint, event: &WebhookEvent) {
    let kind = event.kind.as_str();
    let mut failures = 0_u32;
    loop {
        if shared.closing.load(Ordering::Acquire) {
            return;
        }
        let response = {
            let _flying = InFlight::new(&shared.in_flight);
            shared.sender.send(endpoint, event).await
        };
        if response.is_success() {
            shared.counters.delivered.fetch_add(1, Ordering::Relaxed);
            return;
        }
        failures += 1;
        if !response.is_retryable() {
            shared.counters.failed.fetch_add(1, Ordering::Relaxed);
            log::warn!(
                "webhooks: «{}» rechazó {kind} ({}); no se reintenta",
                endpoint.name,
                describe(&response)
            );
            return;
        }
        if failures >= MAX_ATTEMPTS {
            shared.counters.failed.fetch_add(1, Ordering::Relaxed);
            log::warn!(
                "webhooks: se descartó {kind} para «{}» tras {MAX_ATTEMPTS} intentos (último: {})",
                endpoint.name,
                describe(&response)
            );
            return;
        }
        let delay = retry_delay(failures, response.retry_after, (shared.jitter)());
        log::debug!(
            "webhooks: «{}» no aceptó {kind} ({}); se reintenta en {:.1} s",
            endpoint.name,
            describe(&response),
            delay.as_secs_f64()
        );
        tokio::time::sleep(delay).await;
    }
}

/// Tarea de un destino: entrega sus trabajos de uno en uno y en orden. Termina cuando se sueltan
/// todos los emisores y ya no queda nada en su cola.
async fn run_worker(
    shared: Arc<Shared>,
    endpoint: Arc<WebhookEndpoint>,
    mut queue: mpsc::UnboundedReceiver<Arc<WebhookEvent>>,
) {
    while let Some(event) = queue.recv().await {
        deliver(&shared, &endpoint, &event).await;
        shared.release();
    }
}

/// Un destino activo con su cola y su tarea.
struct Worker {
    endpoint: Arc<WebhookEndpoint>,
    queue: mpsc::UnboundedSender<Arc<WebhookEvent>>,
    task: JoinHandle<()>,
}

/// El servicio de webhooks en marcha. Al soltarlo, detiene sus tareas.
pub struct WebhookService {
    shared: Arc<Shared>,
    workers: Arc<Mutex<Vec<Worker>>>,
    handle: Handle,
    dispatcher: JoinHandle<()>,
}

impl WebhookService {
    /// Suscribe el consumidor `webhooks` al bus y arranca una tarea por destino activo.
    pub(crate) fn start(
        handle: &Handle,
        bus: &EventBus,
        endpoints: Vec<WebhookEndpoint>,
        sender: Arc<dyn WebhookSender>,
    ) -> Self {
        Self::start_with(
            handle,
            bus.subscribe("webhooks", QUEUE_CAPACITY),
            endpoints,
            sender,
            Box::new(rand::random::<f64>),
        )
    }

    /// Como [`WebhookService::start`] pero con la cola de eventos y el azar a la vista, para las
    /// pruebas.
    pub(crate) fn start_with(
        handle: &Handle,
        mut events: mpsc::Receiver<Arc<Event>>,
        endpoints: Vec<WebhookEndpoint>,
        sender: Arc<dyn WebhookSender>,
        jitter: Box<dyn Fn() -> f64 + Send + Sync>,
    ) -> Self {
        let shared = Arc::new(Shared {
            sender,
            jitter,
            pending: AtomicUsize::new(0),
            in_flight: AtomicUsize::new(0),
            closing: AtomicBool::new(false),
            counters: Counters::default(),
        });
        let workers = Arc::new(Mutex::new(Vec::new()));
        let service = Self {
            shared: Arc::clone(&shared),
            workers: Arc::clone(&workers),
            handle: handle.clone(),
            dispatcher: handle.spawn({
                let shared = Arc::clone(&shared);
                let workers = Arc::clone(&workers);
                async move {
                    while let Some(event) = events.recv().await {
                        dispatch(&shared, &workers, &event);
                    }
                }
            }),
        };
        service.reload(endpoints);
        service
    }

    /// Aplica una lista nueva de destinos sin parar el servicio. Un destino igual al anterior
    /// conserva su tarea y su cola; uno cambiado empieza con una cola nueva y la tarea anterior
    /// termina lo que ya tenía; uno que ya no está (o está desactivado) deja de recibir eventos.
    pub(crate) fn reload(&self, endpoints: Vec<WebhookEndpoint>) {
        for endpoint in &endpoints {
            register_secrets(endpoint);
        }
        let mut workers = self.workers.lock().unwrap_or_else(PoisonError::into_inner);
        let mut kept = Vec::new();
        for endpoint in endpoints.into_iter().filter(|e| e.enabled) {
            let existing = workers
                .iter()
                .position(|worker| *worker.endpoint == endpoint)
                .map(|index| workers.swap_remove(index));
            kept.push(existing.unwrap_or_else(|| self.spawn_worker(endpoint)));
        }
        // Los que quedan en `workers` ya no se usan: al soltarlos se cierra su cola y su tarea
        // acaba lo que tenía pendiente.
        *workers = kept;
    }

    fn spawn_worker(&self, endpoint: WebhookEndpoint) -> Worker {
        let endpoint = Arc::new(endpoint);
        let (queue, receiver) = mpsc::unbounded_channel();
        let task = self.handle.spawn(run_worker(
            Arc::clone(&self.shared),
            Arc::clone(&endpoint),
            receiver,
        ));
        Worker {
            endpoint,
            queue,
            task,
        }
    }

    /// Cuántos destinos activos hay.
    pub(crate) fn active_endpoints(&self) -> usize {
        self.workers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    /// Estado del servicio.
    pub(crate) fn stats(&self) -> WebhookStats {
        let counters = &self.shared.counters;
        WebhookStats {
            pending: self.shared.pending.load(Ordering::Acquire),
            delivered: counters.delivered.load(Ordering::Relaxed),
            failed: counters.failed.load(Ordering::Relaxed),
            dropped: counters.dropped_ephemeral.load(Ordering::Relaxed)
                + counters.dropped_critical.load(Ordering::Relaxed),
        }
    }

    /// Deja de aceptar trabajo y espera hasta 1,5 s a lo que está en vuelo. Lo pendiente se pierde y
    /// se anota cuántos eran. Bloquea el hilo: no debe llamarse desde una tarea asíncrona.
    pub(crate) fn stop(&self) {
        self.shared.closing.store(true, Ordering::Release);
        let started = Instant::now();
        while self.shared.in_flight.load(Ordering::Acquire) > 0
            && started.elapsed() < SHUTDOWN_GRACE
        {
            std::thread::sleep(Duration::from_millis(10));
        }
        let lost = self.shared.pending.load(Ordering::Acquire);
        if lost > 0 {
            log::warn!("webhooks: se cierra con {lost} entregas pendientes, que se pierden");
        }
        self.dispatcher.abort();
        for worker in self
            .workers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
        {
            worker.task.abort();
        }
    }
}

impl Drop for WebhookService {
    fn drop(&mut self) {
        self.dispatcher.abort();
        for worker in self
            .workers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
        {
            worker.task.abort();
        }
    }
}

/// Enseña al redactor del registro la dirección y el secreto del destino, por si alguna vez
/// llegaran a una línea (este módulo no los registra: solo usa el nombre).
fn register_secrets(endpoint: &WebhookEndpoint) {
    crate::redact::register_secret(endpoint.url.expose());
    if let Some(secret) = &endpoint.secret {
        crate::redact::register_secret(secret.expose());
    }
}

/// Reparte un evento del bus a los destinos que lo piden.
fn dispatch(shared: &Shared, workers: &Mutex<Vec<Worker>>, event: &Event) {
    if shared.closing.load(Ordering::Acquire) {
        return;
    }
    let workers = workers.lock().unwrap_or_else(PoisonError::into_inner);
    if workers.is_empty() {
        return;
    }
    let Some(webhook) = translate(event, new_event_id()) else {
        return;
    };
    let webhook = Arc::new(webhook);
    for worker in workers
        .iter()
        .filter(|worker| worker.endpoint.accepts(webhook.kind, webhook.platform))
    {
        let lane = webhook.lane();
        if !shared.admit(lane) {
            shared.note_dropped(lane);
            continue;
        }
        if worker.queue.send(Arc::clone(&webhook)).is_err() {
            shared.release();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::redact::Redactor;
    use std::{
        collections::{BTreeSet, HashMap, VecDeque},
        future::pending,
    };
    use syon_app::{
        WebhookEventType, WebhookFormat, WebhookPlatform, WebhookSecret, WebhookSendFuture,
        WebhookStoreError, WebhookUrl, WebhookValue,
    };
    use syon_domain::{EventKind, Platform, Timestamp, User};
    use tokio::time::Instant as TokioInstant;

    /// Una llamada que recibió el emisor de mentira.
    #[derive(Debug, Clone)]
    struct Call {
        endpoint: String,
        user: String,
        id: String,
        kind: WebhookEventType,
        at: TokioInstant,
    }

    /// Emisor de mentira: anota cada llamada y responde según un guion por destino.
    #[derive(Default)]
    struct FakeSender {
        calls: Mutex<Vec<Call>>,
        scripts: Mutex<HashMap<String, VecDeque<DeliveryResponse>>>,
        hang: AtomicBool,
    }

    impl FakeSender {
        fn script(&self, endpoint: &str, responses: Vec<DeliveryResponse>) {
            self.scripts
                .lock()
                .unwrap()
                .insert(endpoint.to_owned(), responses.into());
        }

        fn calls(&self) -> Vec<Call> {
            self.calls.lock().unwrap().clone()
        }

        fn calls_to(&self, endpoint: &str) -> Vec<Call> {
            self.calls()
                .into_iter()
                .filter(|call| call.endpoint == endpoint)
                .collect()
        }
    }

    impl WebhookSender for FakeSender {
        fn send<'a>(
            &'a self,
            endpoint: &'a WebhookEndpoint,
            event: &'a WebhookEvent,
        ) -> WebhookSendFuture<'a> {
            let user = event
                .data
                .iter()
                .find_map(|(key, value)| match (*key, value) {
                    ("username", WebhookValue::Text(text)) => Some(text.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            self.calls.lock().unwrap().push(Call {
                endpoint: endpoint.name.clone(),
                user,
                id: event.id.clone(),
                kind: event.kind,
                at: TokioInstant::now(),
            });
            if self.hang.load(Ordering::Relaxed) {
                return Box::pin(pending());
            }
            let response = self
                .scripts
                .lock()
                .unwrap()
                .get_mut(&endpoint.name)
                .and_then(VecDeque::pop_front)
                .unwrap_or_else(|| DeliveryResponse::received(204, None));
            Box::pin(async move { response })
        }
    }

    struct Harness {
        service: WebhookService,
        events: mpsc::Sender<Arc<Event>>,
        sender: Arc<FakeSender>,
    }

    impl Harness {
        fn new(endpoints: Vec<WebhookEndpoint>) -> Self {
            let (events, receiver) = mpsc::channel(QUEUE_CAPACITY);
            let sender = Arc::new(FakeSender::default());
            let service = WebhookService::start_with(
                &Handle::current(),
                receiver,
                endpoints,
                Arc::clone(&sender) as Arc<dyn WebhookSender>,
                Box::new(|| 1.0),
            );
            Self {
                service,
                events,
                sender,
            }
        }

        async fn publish(&self, platform: Platform, kind: EventKind) {
            let event = Event {
                platform,
                received_at: Timestamp::from_unix_ms(1_764_890_000_000),
                kind,
            };
            self.events.send(Arc::new(event)).await.unwrap();
        }

        async fn reward(&self, platform: Platform, user: &str) {
            self.publish(
                platform,
                EventKind::RewardRedeemed {
                    user: User::new(user),
                    title: "Hidratarse".to_owned(),
                    input: None,
                },
            )
            .await;
        }

        async fn chat(&self, text: &str) {
            use syon_domain::{ChatMessage, ChatRoles, MessageId};
            self.publish(
                Platform::Kick,
                EventKind::Chat(ChatMessage {
                    id: MessageId::new("m"),
                    author: User::new("ana"),
                    author_id: None,
                    roles: ChatRoles::default(),
                    is_self: None,
                    text: text.to_owned(),
                    emotes: Vec::new(),
                    color: None,
                }),
            )
            .await;
        }
    }

    /// Deja correr el reloj virtual hasta que todo lo que podía pasar haya pasado.
    async fn settle() {
        tokio::time::sleep(Duration::from_secs(300)).await;
    }

    fn endpoint(
        name: &str,
        events: &[WebhookEventType],
        platforms: &[WebhookPlatform],
    ) -> WebhookEndpoint {
        WebhookEndpoint {
            id: format!("id-{name}"),
            name: name.to_owned(),
            url: WebhookUrl::parse("http://127.0.0.1:9/hook").unwrap(),
            format: WebhookFormat::Generic,
            events: events.iter().copied().collect(),
            platforms: platforms.iter().copied().collect::<BTreeSet<_>>(),
            secret: None,
            enabled: true,
        }
    }

    fn kick_reward(name: &str) -> WebhookEndpoint {
        endpoint(name, &[WebhookEventType::Reward], &[WebhookPlatform::Kick])
    }

    fn status(code: u16) -> DeliveryResponse {
        DeliveryResponse::received(code, None)
    }

    #[test]
    fn la_espera_crece_con_los_fallos_y_tiene_tope() {
        let secs = |failures, jitter| retry_delay(failures, None, jitter).as_secs_f64();
        assert_eq!(secs(1, 1.0), 2.0);
        assert_eq!(secs(2, 1.0), 4.0);
        assert_eq!(secs(3, 1.0), 8.0);
        assert_eq!(secs(4, 1.0), 16.0);
        assert_eq!(secs(5, 1.0), 30.0);
        assert_eq!(secs(40, 1.0), 30.0);
        assert_eq!(secs(3, 0.0), 0.0);
        assert_eq!(secs(3, 0.5), 4.0);
        assert_eq!(secs(3, 7.0), 8.0);
        assert_eq!(secs(3, -1.0), 0.0);
    }

    #[test]
    fn el_retry_after_manda_sobre_el_retroceso_con_tope_de_30_segundos() {
        let wait = |secs| retry_delay(1, Some(Duration::from_secs(secs)), 0.0);
        assert_eq!(wait(7), Duration::from_secs(7));
        assert_eq!(wait(0), Duration::ZERO);
        assert_eq!(wait(30), Duration::from_secs(30));
        assert_eq!(wait(120), Duration::from_secs(30));
    }

    #[tokio::test(start_paused = true)]
    async fn entrega_solo_a_los_destinos_que_lo_piden() {
        let mut disabled = kick_reward("apagado");
        disabled.enabled = false;
        let harness = Harness::new(vec![
            kick_reward("a"),
            endpoint("b", &[WebhookEventType::Chat], &[WebhookPlatform::Kick]),
            endpoint("c", &[WebhookEventType::Reward], &[WebhookPlatform::Twitch]),
            disabled,
        ]);

        harness.reward(Platform::Kick, "ana").await;
        settle().await;

        let calls = harness.sender.calls();
        assert_eq!(calls.len(), 1, "{calls:?}");
        assert_eq!(calls[0].endpoint, "a");
        assert_eq!(calls[0].kind, WebhookEventType::Reward);
        assert_eq!(calls[0].user, "ana");
        let stats = harness.service.stats();
        assert_eq!((stats.delivered, stats.failed, stats.pending), (1, 0, 0));
        assert_eq!(harness.service.active_endpoints(), 3);
    }

    #[tokio::test(start_paused = true)]
    async fn un_evento_lleva_el_mismo_identificador_a_todos_los_destinos() {
        let harness = Harness::new(vec![kick_reward("a"), kick_reward("b")]);

        harness.reward(Platform::Kick, "ana").await;
        settle().await;

        let calls = harness.sender.calls();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].id, calls[1].id);
        assert_eq!(calls[0].id.len(), 32);
        harness.reward(Platform::Kick, "bob").await;
        settle().await;
        assert_ne!(harness.sender.calls()[2].id, calls[0].id);
    }

    #[tokio::test(start_paused = true)]
    async fn lo_que_no_tiene_tipo_de_webhook_no_se_entrega() {
        let harness = Harness::new(vec![kick_reward("a")]);

        harness
            .publish(Platform::Kick, EventKind::PollDeleted)
            .await;
        settle().await;

        assert!(harness.sender.calls().is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn un_5xx_se_reintenta_tras_la_espera() {
        let harness = Harness::new(vec![kick_reward("a")]);
        harness.sender.script("a", vec![status(503), status(204)]);

        harness.reward(Platform::Kick, "ana").await;
        settle().await;

        let calls = harness.sender.calls();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].id, calls[1].id);
        assert_eq!(calls[1].at - calls[0].at, Duration::from_secs(2));
        let stats = harness.service.stats();
        assert_eq!((stats.delivered, stats.failed, stats.pending), (1, 0, 0));
    }

    #[tokio::test(start_paused = true)]
    async fn un_retry_after_manda_y_se_limita_a_30_segundos() {
        for (asked, expected) in [(7, 7), (120, 30)] {
            let harness = Harness::new(vec![kick_reward("a")]);
            harness.sender.script(
                "a",
                vec![
                    DeliveryResponse::received(429, Some(Duration::from_secs(asked))),
                    status(200),
                ],
            );

            harness.reward(Platform::Kick, "ana").await;
            settle().await;

            let calls = harness.sender.calls();
            assert_eq!(calls.len(), 2, "{asked}");
            assert_eq!(calls[1].at - calls[0].at, Duration::from_secs(expected));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn un_4xx_no_se_reintenta() {
        let harness = Harness::new(vec![kick_reward("a")]);
        harness.sender.script("a", vec![status(404), status(204)]);

        harness.reward(Platform::Kick, "ana").await;
        settle().await;

        assert_eq!(harness.sender.calls().len(), 1);
        let stats = harness.service.stats();
        assert_eq!((stats.delivered, stats.failed, stats.pending), (0, 1, 0));
    }

    #[tokio::test(start_paused = true)]
    async fn un_destino_invalido_no_se_reintenta() {
        let harness = Harness::new(vec![kick_reward("a")]);
        harness
            .sender
            .script("a", vec![DeliveryResponse::rejected("destino no válido")]);

        harness.reward(Platform::Kick, "ana").await;
        settle().await;

        assert_eq!(harness.sender.calls().len(), 1);
        assert_eq!(harness.service.stats().failed, 1);
    }

    #[tokio::test(start_paused = true)]
    async fn tras_cuatro_intentos_se_da_por_perdida() {
        let harness = Harness::new(vec![kick_reward("a")]);
        harness.sender.script("a", vec![status(500); 8]);

        harness.reward(Platform::Kick, "ana").await;
        settle().await;

        let calls = harness.sender.calls();
        assert_eq!(calls.len(), 4);
        let gaps: Vec<_> = calls
            .windows(2)
            .map(|pair| pair[1].at - pair[0].at)
            .collect();
        assert_eq!(
            gaps,
            [
                Duration::from_secs(2),
                Duration::from_secs(4),
                Duration::from_secs(8)
            ]
        );
        let stats = harness.service.stats();
        assert_eq!((stats.delivered, stats.failed, stats.pending), (0, 1, 0));
    }

    #[tokio::test(start_paused = true)]
    async fn un_destino_en_reintento_no_retrasa_a_otro() {
        let harness = Harness::new(vec![kick_reward("lento"), kick_reward("rapido")]);
        harness
            .sender
            .script("lento", vec![status(503), status(204)]);

        harness.reward(Platform::Kick, "ana").await;
        settle().await;

        let slow = harness.sender.calls_to("lento");
        let fast = harness.sender.calls_to("rapido");
        assert_eq!(slow.len(), 2);
        assert_eq!(fast.len(), 1);
        assert_eq!(fast[0].at, slow[0].at);
        assert_eq!(slow[1].at - fast[0].at, Duration::from_secs(2));
    }

    #[tokio::test(start_paused = true)]
    async fn un_destino_entrega_en_orden_y_reintenta_antes_de_pasar_al_siguiente() {
        let harness = Harness::new(vec![kick_reward("a")]);
        harness.sender.script("a", vec![status(503)]);

        harness.reward(Platform::Kick, "u1").await;
        harness.reward(Platform::Kick, "u2").await;
        settle().await;

        let users: Vec<_> = harness
            .sender
            .calls_to("a")
            .into_iter()
            .map(|call| call.user)
            .collect();
        assert_eq!(users, ["u1", "u1", "u2"]);
        assert_eq!(harness.service.stats().delivered, 2);
    }

    #[tokio::test(start_paused = true)]
    async fn los_efimeros_se_descartan_al_80_y_los_criticos_al_100_por_cien() {
        let harness = Harness::new(vec![endpoint(
            "a",
            &[WebhookEventType::Chat, WebhookEventType::Reward],
            &[WebhookPlatform::Kick],
        )]);
        harness.sender.hang.store(true, Ordering::Relaxed);

        for _ in 0..(EPHEMERAL_LIMIT + 5) {
            harness.chat("hola").await;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        let stats = harness.service.stats();
        assert_eq!((stats.pending, stats.dropped), (EPHEMERAL_LIMIT, 5));

        for _ in 0..3 {
            harness.reward(Platform::Kick, "ana").await;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        let stats = harness.service.stats();
        assert_eq!((stats.pending, stats.dropped), (EPHEMERAL_LIMIT + 3, 5));

        for _ in 0..(MAX_PENDING - EPHEMERAL_LIMIT) {
            harness.reward(Platform::Kick, "ana").await;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        let stats = harness.service.stats();
        assert_eq!((stats.pending, stats.dropped), (MAX_PENDING, 8));

        harness.chat("otro").await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        let stats = harness.service.stats();
        assert_eq!((stats.pending, stats.dropped), (MAX_PENDING, 9));
    }

    #[test]
    fn admit_respeta_el_tope_de_cada_carril() {
        let shared = Shared {
            sender: Arc::new(FakeSender::default()),
            jitter: Box::new(|| 0.0),
            pending: AtomicUsize::new(EPHEMERAL_LIMIT - 1),
            in_flight: AtomicUsize::new(0),
            closing: AtomicBool::new(false),
            counters: Counters::default(),
        };
        assert!(shared.admit(WebhookLane::Ephemeral));
        assert!(!shared.admit(WebhookLane::Ephemeral));
        assert!(shared.admit(WebhookLane::Critical));
        shared.pending.store(MAX_PENDING - 1, Ordering::Relaxed);
        assert!(shared.admit(WebhookLane::Critical));
        assert!(!shared.admit(WebhookLane::Critical));
        shared.release();
        assert!(shared.admit(WebhookLane::Critical));
    }

    #[tokio::test(start_paused = true)]
    async fn recargar_cambia_los_destinos_sin_parar_el_servicio() {
        let harness = Harness::new(vec![kick_reward("a")]);

        harness.reward(Platform::Kick, "u1").await;
        settle().await;
        harness.service.reload(vec![kick_reward("b")]);
        harness.reward(Platform::Kick, "u2").await;
        settle().await;
        let mut off = kick_reward("a");
        off.enabled = false;
        harness.service.reload(vec![kick_reward("b"), off]);
        harness.reward(Platform::Kick, "u3").await;
        settle().await;

        let users = |name: &str| -> Vec<String> {
            harness
                .sender
                .calls_to(name)
                .into_iter()
                .map(|call| call.user)
                .collect()
        };
        assert_eq!(users("a"), ["u1"]);
        assert_eq!(users("b"), ["u2", "u3"]);
        assert_eq!(harness.service.active_endpoints(), 1);
        harness.service.reload(Vec::new());
        assert_eq!(harness.service.active_endpoints(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn recargar_un_destino_igual_conserva_su_cola() {
        let harness = Harness::new(vec![kick_reward("a")]);
        harness.sender.hang.store(true, Ordering::Relaxed);

        harness.reward(Platform::Kick, "u1").await;
        harness.reward(Platform::Kick, "u2").await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        harness.service.reload(vec![kick_reward("a")]);
        tokio::time::sleep(Duration::from_secs(1)).await;

        assert_eq!(harness.sender.calls().len(), 1);
        assert_eq!(harness.service.stats().pending, 2);
        assert_eq!(harness.service.active_endpoints(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn el_destino_cambiado_empieza_con_cola_nueva() {
        let harness = Harness::new(vec![kick_reward("a")]);

        let mut changed = kick_reward("a");
        changed.platforms.insert(WebhookPlatform::Twitch);
        harness.service.reload(vec![changed]);
        harness.reward(Platform::Twitch, "u1").await;
        settle().await;

        assert_eq!(harness.sender.calls_to("a").len(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn tras_stop_no_se_acepta_trabajo() {
        let harness = Harness::new(vec![kick_reward("a")]);

        harness.service.stop();
        harness.reward(Platform::Kick, "ana").await;
        settle().await;

        assert!(harness.sender.calls().is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn stop_espera_a_lo_que_esta_en_vuelo_solo_hasta_el_plazo() {
        let harness = Harness::new(vec![kick_reward("a")]);
        harness.sender.hang.store(true, Ordering::Relaxed);
        harness.reward(Platform::Kick, "ana").await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(harness.sender.calls().len(), 1);

        let started = Instant::now();
        harness.service.stop();

        let waited = started.elapsed();
        assert!(waited >= Duration::from_millis(1400), "{waited:?}");
        assert!(waited < Duration::from_secs(5), "{waited:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn registra_la_direccion_y_el_secreto_en_el_redactor() {
        let mut secret_endpoint = kick_reward("a");
        secret_endpoint.url =
            WebhookUrl::parse("https://hooks.example.com/ruta/URL-QUE-NO-SALE-77").unwrap();
        secret_endpoint.secret = Some(WebhookSecret::new("FIRMA-QUE-NO-SALE-77").unwrap());
        let _harness = Harness::new(vec![secret_endpoint]);

        let line =
            "fallo en https://hooks.example.com/ruta/URL-QUE-NO-SALE-77 con FIRMA-QUE-NO-SALE-77";
        assert_eq!(
            Redactor::new(None).redact(line),
            "fallo en [REDACTADO] con [REDACTADO]"
        );
    }

    struct FakeStore(Result<Vec<WebhookEndpoint>, ()>);

    impl WebhookEndpointStore for FakeStore {
        fn load(&self) -> Result<Vec<WebhookEndpoint>, WebhookStoreError> {
            self.0.clone().map_err(|()| WebhookStoreError::Invalid {
                path: "webhooks.toml".into(),
                detail: "destino 1 («a»): ilegible".to_owned(),
            })
        }

        fn save(&self, _: &[WebhookEndpoint]) -> Result<(), WebhookStoreError> {
            panic!("arrancar no debe escribir en el almacén");
        }
    }

    #[test]
    fn cargar_los_destinos_nunca_falla_hacia_fuera_ni_escribe() {
        let endpoints = vec![kick_reward("a")];
        assert_eq!(load_endpoints(&FakeStore(Ok(endpoints.clone()))), endpoints);
        assert!(load_endpoints(&FakeStore(Err(()))).is_empty());
    }
}
