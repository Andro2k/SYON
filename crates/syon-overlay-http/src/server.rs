//! Servidor local: escucha solo en `127.0.0.1`, sirve el `Router` de Axum con el parser HTTP/1 de Hyper
//! (para fijar sus límites) y publica los eventos a las pantallas conectadas.

use crate::badges;
use crate::{
    hub::{Hub, Queue},
    json::{self, Topic},
    media::MediaRegistry,
    pages,
};
use axum::{
    Router,
    body::Body,
    extract::{
        Path, Query, Request, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use hyper::server::conn::http1;
use hyper_util::{
    rt::{TokioIo, TokioTimer},
    service::TowerToHyperService,
};
use std::{
    collections::HashMap,
    error::Error,
    fmt, io,
    net::{Ipv4Addr, SocketAddr, TcpListener as StdTcpListener},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use subtle::ConstantTimeEq;
use syon_app::{OverlayError, OverlayEvent, OverlayPublisher, OverlayToken};
use tokio::{
    io::AsyncWriteExt,
    net::{TcpListener, TcpStream},
    runtime::Handle,
    sync::Semaphore,
    task::{JoinHandle, JoinSet},
    time::MissedTickBehavior,
};

/// Bytes máximos de la cabecera de una petición.
pub(crate) const MAX_HEADER_BYTES: usize = 8 * 1024;
/// Plazo para recibir la cabecera completa de una petición.
pub(crate) const HEADER_READ_TIMEOUT: Duration = Duration::from_secs(5);
/// Conexiones abiertas a la vez; las siguientes reciben `503`.
pub(crate) const MAX_CONNECTIONS: usize = 32;
/// Cada cuánto se manda un `ping` a las pantallas.
pub(crate) const PING_INTERVAL: Duration = Duration::from_secs(15);
/// Tamaño máximo de lo que una página puede mandar por el WebSocket.
pub(crate) const MAX_CLIENT_FRAME: usize = 4 * 1024;

const CSP: &str = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; \
    connect-src 'self'; media-src 'self'; \
    img-src 'self' data: https://static-cdn.jtvnw.net https://files.kick.com https://i.ytimg.com https://yt3.ggpht.com https://yt4.ggpht.com; \
    base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

const RESPONSE_503: &[u8] =
    b"HTTP/1.1 503 Service Unavailable\r\nConnection: close\r\nContent-Length: 0\r\n\r\n";

/// Límites del servidor. Los de producción son las constantes de este módulo; las pruebas los acortan.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Limits {
    pub(crate) header_read_timeout: Duration,
    pub(crate) max_connections: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            header_read_timeout: HEADER_READ_TIMEOUT,
            max_connections: MAX_CONNECTIONS,
        }
    }
}

/// No se pudo arrancar el servidor.
#[derive(Debug)]
pub enum OverlayServerError {
    /// El puerto está ocupado o no se pudo abrir.
    Bind {
        /// Puerto pedido.
        port: u16,
        /// Error original del sistema.
        source: io::Error,
    },
}

impl fmt::Display for OverlayServerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bind { port, source } if source.kind() == io::ErrorKind::AddrInUse => write!(
                f,
                "el puerto {port} del overlay ya está en uso; cierra el otro programa o cambia overlay.port"
            ),
            Self::Bind { port, source } => {
                write!(f, "no se pudo abrir el puerto {port} del overlay: {source}")
            }
        }
    }
}

impl Error for OverlayServerError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Bind { source, .. } => Some(source),
        }
    }
}

/// Estado compartido por el servidor y por quien publica.
struct Shared {
    token: OverlayToken,
    port: u16,
    media: MediaRegistry,
    hub: Mutex<Hub>,
    closed: AtomicBool,
}

impl Shared {
    fn hub(&self) -> std::sync::MutexGuard<'_, Hub> {
        self.hub.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Servidor de overlays en marcha. Al soltarlo (o con [`OverlayServer::shutdown`]) deja de aceptar
/// conexiones y cierra las abiertas: no queda ninguna tarea suelta.
pub struct OverlayServer {
    shared: Arc<Shared>,
    addr: SocketAddr,
    task: JoinHandle<()>,
}

impl fmt::Debug for OverlayServer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OverlayServer")
            .field("addr", &self.addr)
            .finish_non_exhaustive()
    }
}

impl OverlayServer {
    /// Abre `127.0.0.1:<port>` y empieza a servir en el runtime de `handle`. El puerto se abre antes de
    /// volver, así que un puerto ocupado es un error explícito y no una tarea que muere a solas. Con
    /// `0` el sistema elige uno libre ([`OverlayServer::local_addr`] dice cuál).
    pub fn bind(
        handle: &Handle,
        port: u16,
        token: OverlayToken,
    ) -> Result<Self, OverlayServerError> {
        Self::bind_with_limits(handle, port, token, Limits::default())
    }

    pub(crate) fn bind_with_limits(
        handle: &Handle,
        port: u16,
        token: OverlayToken,
        limits: Limits,
    ) -> Result<Self, OverlayServerError> {
        let bind_error = |source| OverlayServerError::Bind { port, source };
        let std_listener = StdTcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(bind_error)?;
        std_listener.set_nonblocking(true).map_err(bind_error)?;
        let addr = std_listener.local_addr().map_err(bind_error)?;
        let listener = {
            let _guard = handle.enter();
            TcpListener::from_std(std_listener).map_err(bind_error)?
        };
        let shared = Arc::new(Shared {
            token,
            port: addr.port(),
            media: MediaRegistry::default(),
            hub: Mutex::new(Hub::default()),
            closed: AtomicBool::new(false),
        });
        let task = handle.spawn(accept_loop(listener, Arc::clone(&shared), limits));
        Ok(Self { shared, addr, task })
    }

    /// Dirección en la que escucha, siempre de loopback.
    pub fn local_addr(&self) -> SocketAddr {
        self.addr
    }

    /// Publicador hacia las pantallas; no espera a ninguna.
    pub fn publisher(&self) -> Arc<dyn OverlayPublisher> {
        Arc::new(Publisher {
            shared: Arc::clone(&self.shared),
        })
    }

    /// Pantallas conectadas ahora mismo.
    pub fn connections(&self) -> usize {
        self.shared.hub().connections()
    }

    /// Detiene el servidor y cierra sus conexiones.
    pub fn shutdown(self) {
        drop(self);
    }
}

impl Drop for OverlayServer {
    fn drop(&mut self) {
        self.shared.closed.store(true, Ordering::Relaxed);
        // Abortar la tarea suelta su `JoinSet`, que aborta cada conexión.
        self.task.abort();
    }
}

struct Publisher {
    shared: Arc<Shared>,
}

impl OverlayPublisher for Publisher {
    fn publish(&self, event: OverlayEvent) -> Result<usize, OverlayError> {
        if self.shared.closed.load(Ordering::Relaxed) {
            return Err(OverlayError::Unavailable);
        }
        let encoded = json::encode(&event, &self.shared.media)?;
        Ok(self.shared.hub().publish(encoded))
    }
}

async fn accept_loop(listener: TcpListener, shared: Arc<Shared>, limits: Limits) {
    let router = router(Arc::clone(&shared));
    let permits = Arc::new(Semaphore::new(limits.max_connections));
    let mut connections = JoinSet::new();
    loop {
        // Se recogen las conexiones ya terminadas para que el conjunto no crezca.
        while connections.try_join_next().is_some() {}
        let (stream, _) = match listener.accept().await {
            Ok(accepted) => accepted,
            Err(error) => {
                log::warn!("overlay: no se pudo aceptar una conexión: {error}");
                tokio::time::sleep(Duration::from_millis(50)).await;
                continue;
            }
        };
        let Ok(permit) = Arc::clone(&permits).try_acquire_owned() else {
            connections.spawn(reject_busy(stream));
            continue;
        };
        let router = router.clone();
        connections.spawn(async move {
            let _permit = permit;
            serve_connection(stream, router, limits).await;
        });
    }
}

/// Responde `503` a una conexión de más y la cierra, sin interpretar lo que mande.
async fn reject_busy(mut stream: TcpStream) {
    let _ = stream.write_all(RESPONSE_503).await;
    let _ = stream.shutdown().await;
}

async fn serve_connection(stream: TcpStream, router: Router, limits: Limits) {
    let service = TowerToHyperService::new(router);
    let connection = http1::Builder::new()
        .max_buf_size(MAX_HEADER_BYTES)
        .timer(TokioTimer::new())
        .header_read_timeout(limits.header_read_timeout)
        .serve_connection(TokioIo::new(stream), service)
        .with_upgrades();
    if let Err(error) = connection.await {
        log::debug!("overlay: conexión cerrada con error: {error}");
    }
}

fn router(shared: Arc<Shared>) -> Router {
    Router::new()
        .route("/ws", get(websocket))
        .route("/media/{id}", get(media))
        .route("/widgets/{slug}", get(widget_page))
        .route("/badges/{file}", get(badge))
        .route("/{page}", get(page))
        .fallback(not_found)
        .layer(middleware::from_fn_with_state(Arc::clone(&shared), guard))
        .with_state(shared)
}

/// Método, `Host` y token de toda petición, y las cabeceras de seguridad de toda respuesta.
async fn guard(State(shared): State<Arc<Shared>>, request: Request, next: Next) -> Response {
    let response = match check(&shared, &request) {
        Ok(()) => next.run(request).await,
        Err(status) => {
            let mut response = Response::new(Body::empty());
            *response.status_mut() = status;
            if status == StatusCode::METHOD_NOT_ALLOWED {
                response
                    .headers_mut()
                    .insert(header::ALLOW, HeaderValue::from_static("GET, HEAD"));
            }
            response
        }
    };
    with_security_headers(response)
}

fn check(shared: &Shared, request: &Request) -> Result<(), StatusCode> {
    if !matches!(*request.method(), Method::GET | Method::HEAD) {
        return Err(StatusCode::METHOD_NOT_ALLOWED);
    }
    if !host_is_loopback(request.headers(), shared.port) {
        return Err(StatusCode::MISDIRECTED_REQUEST);
    }
    let given = query_param(request.uri().query(), "token").unwrap_or_default();
    let expected = shared.token.expose_secret();
    if bool::from(given.as_bytes().ct_eq(expected.as_bytes())) {
        Ok(())
    } else {
        Err(StatusCode::FORBIDDEN)
    }
}

/// Solo `127.0.0.1:<puerto>` y `localhost:<puerto>`: otro nombre sería un ataque de reenlace de DNS.
fn host_is_loopback(headers: &HeaderMap, port: u16) -> bool {
    let mut hosts = headers.get_all(header::HOST).iter();
    let (Some(host), None) = (hosts.next(), hosts.next()) else {
        return false;
    };
    let Ok(host) = host.to_str() else {
        return false;
    };
    let host = host.to_ascii_lowercase();
    host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}")
}

/// Valor de `name` en una cadena de consulta, sin decodificar: el token y los temas son ASCII simple.
fn query_param<'a>(query: Option<&'a str>, name: &str) -> Option<&'a str> {
    query?
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value)
}

fn with_security_headers(mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CSP),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    response
}

async fn not_found() -> StatusCode {
    StatusCode::NOT_FOUND
}

async fn badge(Path(file): Path<String>) -> Response {
    match badges::lookup(&file) {
        Some((kind, bytes)) => ([(header::CONTENT_TYPE, kind)], bytes).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn page(Path(page): Path<String>) -> Response {
    serve_page(&page)
}

async fn widget_page(Path(slug): Path<String>) -> Response {
    if json::widget_from_slug(&slug).is_none() {
        return StatusCode::NOT_FOUND.into_response();
    }
    serve_page(&format!("widgets/{slug}"))
}

fn serve_page(route: &str) -> Response {
    match pages::lookup(route) {
        Some(html) => ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], html).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn media(
    State(shared): State<Arc<Shared>>,
    Path(id): Path<String>,
    method: Method,
    headers: HeaderMap,
) -> Response {
    shared.media.serve(&id, &method, &headers).await
}

async fn websocket(
    State(shared): State<Arc<Shared>>,
    Query(query): Query<HashMap<String, String>>,
    upgrade: WebSocketUpgrade,
) -> Response {
    let Some(topic) = query.get("topic").and_then(|name| Topic::parse(name)) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    upgrade
        .max_message_size(MAX_CLIENT_FRAME)
        .max_frame_size(MAX_CLIENT_FRAME)
        .on_upgrade(move |socket| run_socket(socket, shared, topic))
}

/// Quita la conexión del hub al terminar, por cualquier camino, y avisa si perdió mensajes.
struct Registration {
    shared: Arc<Shared>,
    id: u64,
    queue: Arc<Queue>,
}

impl Drop for Registration {
    fn drop(&mut self) {
        self.shared.hub().unregister(self.id);
        let dropped = self.queue.dropped();
        if dropped > 0 {
            log::warn!("overlay: una pantalla perdió {dropped} mensajes por ir lenta");
        }
    }
}

async fn run_socket(mut socket: WebSocket, shared: Arc<Shared>, topic: Topic) {
    let (id, queue) = shared.hub().register(topic);
    let _registration = Registration {
        shared: Arc::clone(&shared),
        id,
        queue: Arc::clone(&queue),
    };
    let mut ping = tokio::time::interval(PING_INTERVAL);
    ping.set_missed_tick_behavior(MissedTickBehavior::Delay);
    ping.tick().await; // el primer tick es inmediato
    loop {
        if !flush(&mut socket, &queue).await {
            return;
        }
        tokio::select! {
            () = queue.wait() => {}
            _ = ping.tick() => {
                if socket.send(Message::Ping(Vec::new().into())).await.is_err() {
                    return;
                }
            }
            incoming = socket.recv() => match incoming {
                // Las páginas solo escuchan: lo que manden se descarta. Una trama que pase del
                // límite hace que el WebSocket falle y la conexión se cierre.
                Some(Ok(Message::Close(_)) | Err(_)) | None => return,
                Some(Ok(_)) => {}
            },
        }
    }
}

/// Envía lo pendiente. `false` si la conexión se rompió.
async fn flush(socket: &mut WebSocket, queue: &Queue) -> bool {
    for message in queue.take_all() {
        if socket.send(Message::Text(message.into())).await.is_err() {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests;
