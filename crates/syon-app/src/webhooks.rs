//! Modelo y puertos de los webhooks salientes ([diseño 014](../../../docs/designs/014-webhooks-salientes.md)).
//!
//! Aquí solo hay datos y reglas puras: qué es un destino, qué eventos existen, cómo se clasifica
//! una respuesta para decidir si se reintenta y qué necesita el núcleo del exterior (enviar y
//! guardar). Formatear la carga, firmarla y hacer el `POST` es trabajo del adaptador.

use std::{
    collections::BTreeSet, error::Error, fmt, future::Future, io, path::PathBuf, pin::Pin,
    time::Duration,
};
use syon_domain::Platform;

/// Longitud máxima del nombre de un destino, contada en caracteres.
pub const MAX_WEBHOOK_NAME_CHARS: usize = 64;

/// Origen de un evento de webhook: una plataforma o la propia aplicación (la música y la prueba).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WebhookPlatform {
    /// Kick.
    Kick,
    /// Twitch.
    Twitch,
    /// YouTube.
    YouTube,
    /// Eventos que no vienen de una plataforma.
    App,
}

impl WebhookPlatform {
    /// Nombre estable que viaja en la carga y en `webhooks.toml`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Kick => "kick",
            Self::Twitch => "twitch",
            Self::YouTube => "youtube",
            Self::App => "app",
        }
    }

    /// Lee el nombre estable; `None` si no es uno de los conocidos.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "kick" => Some(Self::Kick),
            "twitch" => Some(Self::Twitch),
            "youtube" => Some(Self::YouTube),
            "app" => Some(Self::App),
            _ => None,
        }
    }
}

impl From<Platform> for WebhookPlatform {
    fn from(platform: Platform) -> Self {
        match platform {
            Platform::Kick => Self::Kick,
            Platform::Twitch => Self::Twitch,
            Platform::YouTube => Self::YouTube,
        }
    }
}

/// Carril de la cola de entrega: los críticos se conservan hasta el final; los efímeros se
/// descartan antes cuando la cola se llena.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebhookLane {
    /// No se descarta mientras haya sitio.
    Critical,
    /// Se descarta al llegar a la reserva de los críticos.
    Ephemeral,
}

/// Tipo de evento que un destino puede recibir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WebhookEventType {
    /// Alguien se suscribió o renovó; lleva los meses acumulados.
    Subscription,
    /// Alguien regaló suscripciones.
    SubGift,
    /// Alguien empezó a seguir el canal.
    Follow,
    /// Cambió el total de seguidores.
    Followers,
    /// Alguien canjeó una recompensa.
    Reward,
    /// El directo comenzó.
    StreamStarted,
    /// El directo terminó.
    StreamEnded,
    /// Mensaje de chat.
    Chat,
    /// Cambió la canción que suena.
    Music,
    /// Envío de prueba: no se suscribe ni pasa por la cola.
    Test,
}

/// Tipos a los que un destino puede suscribirse (todos menos [`WebhookEventType::Test`]).
pub const SUBSCRIBABLE_WEBHOOK_EVENTS: [WebhookEventType; 9] = [
    WebhookEventType::Subscription,
    WebhookEventType::SubGift,
    WebhookEventType::Follow,
    WebhookEventType::Followers,
    WebhookEventType::Reward,
    WebhookEventType::StreamStarted,
    WebhookEventType::StreamEnded,
    WebhookEventType::Chat,
    WebhookEventType::Music,
];

impl WebhookEventType {
    /// Nombre estable que viaja en la carga y en `webhooks.toml`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Subscription => "subscription",
            Self::SubGift => "sub_gift",
            Self::Follow => "follow",
            Self::Followers => "followers",
            Self::Reward => "reward",
            Self::StreamStarted => "stream_started",
            Self::StreamEnded => "stream_ended",
            Self::Chat => "chat",
            Self::Music => "music",
            Self::Test => "test",
        }
    }

    /// Lee el nombre estable; `None` si no es uno de los conocidos.
    pub fn parse(text: &str) -> Option<Self> {
        [Self::Test]
            .into_iter()
            .chain(SUBSCRIBABLE_WEBHOOK_EVENTS)
            .find(|kind| kind.as_str() == text)
    }

    /// Carril por el que entra en la cola de entrega.
    pub const fn lane(self) -> WebhookLane {
        match self {
            Self::Followers | Self::Chat | Self::Music => WebhookLane::Ephemeral,
            _ => WebhookLane::Critical,
        }
    }
}

/// Formato de la carga que recibe un destino.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebhookFormat {
    /// Sobre JSON propio de SYON, firmado si el destino tiene secreto.
    Generic,
    /// Inserción (`embed`) para un webhook de Discord, sin firma.
    Discord,
}

impl WebhookFormat {
    /// Nombre estable que se guarda en `webhooks.toml`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Generic => "generic",
            Self::Discord => "discord",
        }
    }

    /// Lee el nombre estable; `None` si no es uno de los conocidos.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "generic" => Some(Self::Generic),
            "discord" => Some(Self::Discord),
            _ => None,
        }
    }
}

/// Motivo por el que un destino no es válido. Nunca reproduce la dirección ni el secreto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebhookEndpointError {
    /// El identificador está vacío.
    EmptyId,
    /// El nombre está vacío.
    EmptyName,
    /// El nombre supera [`MAX_WEBHOOK_NAME_CHARS`] caracteres.
    NameTooLong,
    /// La dirección no es válida; el texto dice qué falla, sin citarla.
    InvalidUrl(&'static str),
    /// El secreto está vacío.
    EmptySecret,
    /// No hay ningún evento elegido.
    NoEvents,
    /// El tipo `test` no se puede suscribir.
    TestNotSubscribable,
    /// No hay ninguna plataforma elegida.
    NoPlatforms,
    /// Un webhook de Discord exige `https`.
    DiscordNeedsHttps,
    /// Los destinos de formato Discord no se firman.
    DiscordHasNoSecret,
    /// Otro destino de la lista tiene el mismo identificador.
    DuplicateId,
    /// Otro destino de la lista tiene el mismo nombre (sin distinguir mayúsculas).
    DuplicateName,
}

impl fmt::Display for WebhookEndpointError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyId => f.write_str("el destino no tiene identificador"),
            Self::EmptyName => f.write_str("el destino no tiene nombre"),
            Self::NameTooLong => write!(
                f,
                "el nombre supera el máximo de {MAX_WEBHOOK_NAME_CHARS} caracteres"
            ),
            Self::InvalidUrl(reason) => write!(f, "dirección no válida: {reason}"),
            Self::EmptySecret => f.write_str("el secreto no puede estar vacío"),
            Self::NoEvents => f.write_str("hay que elegir al menos un evento"),
            Self::TestNotSubscribable => f.write_str("el evento `test` no se puede suscribir"),
            Self::NoPlatforms => f.write_str("hay que elegir al menos una plataforma"),
            Self::DiscordNeedsHttps => f.write_str("un webhook de Discord exige `https`"),
            Self::DiscordHasNoSecret => {
                f.write_str("los destinos de Discord no llevan secreto de firma")
            }
            Self::DuplicateId => f.write_str("hay otro destino con el mismo identificador"),
            Self::DuplicateName => f.write_str("hay otro destino con el mismo nombre"),
        }
    }
}

impl Error for WebhookEndpointError {}

/// Dirección de un destino. Contiene secretos (el token de Discord va en la ruta): `Debug` solo
/// muestra el host y nada la imprime salvo [`WebhookUrl::expose`].
#[derive(Clone, PartialEq, Eq)]
pub struct WebhookUrl {
    text: String,
    host: String,
    https: bool,
}

impl WebhookUrl {
    /// Valida una dirección `http` o `https` con host, sin usuario ni contraseña.
    pub fn parse(text: &str) -> Result<Self, WebhookEndpointError> {
        use WebhookEndpointError::InvalidUrl;
        let text = text.trim();
        if text.is_empty() {
            return Err(InvalidUrl("está vacía"));
        }
        if text.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(InvalidUrl("contiene espacios o caracteres de control"));
        }
        let (scheme, rest) = text
            .split_once("://")
            .ok_or(InvalidUrl("falta el esquema (`http://` o `https://`)"))?;
        let https = if scheme.eq_ignore_ascii_case("https") {
            true
        } else if scheme.eq_ignore_ascii_case("http") {
            false
        } else {
            return Err(InvalidUrl("solo se admite `http` o `https`"));
        };
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        if authority.contains('@') {
            return Err(InvalidUrl("no puede llevar usuario ni contraseña"));
        }
        let (host, port) = if let Some(inner) = authority.strip_prefix('[') {
            let (host, after) = inner
                .split_once(']')
                .ok_or(InvalidUrl("el host IPv6 no se cierra"))?;
            (host, after.strip_prefix(':'))
        } else {
            match authority.split_once(':') {
                Some((host, port)) => (host, Some(port)),
                None => (authority, None),
            }
        };
        if host.is_empty() {
            return Err(InvalidUrl("falta el host"));
        }
        if let Some(port) = port
            && !matches!(port.parse::<u16>(), Ok(1..))
        {
            return Err(InvalidUrl("el puerto no es válido"));
        }
        Ok(Self {
            text: text.to_owned(),
            host: host.to_ascii_lowercase(),
            https,
        })
    }

    /// Dirección completa. Solo para enviarla: nunca se registra ni se imprime.
    pub fn expose(&self) -> &str {
        &self.text
    }

    /// Host en minúsculas, sin puerto: lo único de la dirección que se puede mostrar.
    pub fn host(&self) -> &str {
        &self.host
    }

    /// `true` si el esquema es `https`.
    pub fn is_https(&self) -> bool {
        self.https
    }

    /// `true` si el host es de Discord (`discord.com`, `discordapp.com` o un subdominio).
    pub fn is_discord(&self) -> bool {
        ["discord.com", "discordapp.com"].iter().any(|domain| {
            self.host == *domain
                || self
                    .host
                    .strip_suffix(domain)
                    .is_some_and(|prefix| prefix.ends_with('.'))
        })
    }
}

impl fmt::Debug for WebhookUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WebhookUrl")
            .field("host", &self.host)
            .finish_non_exhaustive()
    }
}

/// Secreto con el que se firman las cargas genéricas. `Debug` nunca lo imprime.
#[derive(Clone, PartialEq, Eq)]
pub struct WebhookSecret(String);

impl WebhookSecret {
    /// Acepta cualquier texto no vacío, sin recortarlo: se firma con sus bytes exactos.
    pub fn new(secret: impl Into<String>) -> Result<Self, WebhookEndpointError> {
        let secret = secret.into();
        if secret.is_empty() {
            return Err(WebhookEndpointError::EmptySecret);
        }
        Ok(Self(secret))
    }

    /// Texto del secreto. Solo para firmar o guardar.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for WebhookSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("WebhookSecret(<oculto>)")
    }
}

/// Un destino configurado por el streamer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebhookEndpoint {
    /// Identificador estable y aleatorio.
    pub id: String,
    /// Nombre que se muestra y que usa el registro; nunca la dirección.
    pub name: String,
    /// Dirección a la que se hace el `POST`.
    pub url: WebhookUrl,
    /// Formato de la carga.
    pub format: WebhookFormat,
    /// Eventos que recibe. Con la lista vacía el destino no es válido y no se envía nada.
    pub events: BTreeSet<WebhookEventType>,
    /// Orígenes de los que recibe eventos.
    pub platforms: BTreeSet<WebhookPlatform>,
    /// Secreto de firma; solo en destinos genéricos.
    pub secret: Option<WebhookSecret>,
    /// Interruptor del destino.
    pub enabled: bool,
}

impl WebhookEndpoint {
    /// Comprueba las reglas del destino antes de guardarlo o usarlo.
    pub fn validate(&self) -> Result<(), WebhookEndpointError> {
        use WebhookEndpointError::{
            DiscordHasNoSecret, DiscordNeedsHttps, EmptyId, EmptyName, NameTooLong, NoEvents,
            NoPlatforms, TestNotSubscribable,
        };
        if self.id.is_empty() {
            return Err(EmptyId);
        }
        let name = self.name.trim();
        if name.is_empty() {
            return Err(EmptyName);
        }
        if name.chars().count() > MAX_WEBHOOK_NAME_CHARS {
            return Err(NameTooLong);
        }
        if self.events.is_empty() {
            return Err(NoEvents);
        }
        if self.events.contains(&WebhookEventType::Test) {
            return Err(TestNotSubscribable);
        }
        if self.platforms.is_empty() {
            return Err(NoPlatforms);
        }
        if (self.format == WebhookFormat::Discord || self.url.is_discord()) && !self.url.is_https()
        {
            return Err(DiscordNeedsHttps);
        }
        if self.format == WebhookFormat::Discord && self.secret.is_some() {
            return Err(DiscordHasNoSecret);
        }
        Ok(())
    }

    /// `true` si el destino está activo y pidió este tipo de evento de este origen.
    pub fn accepts(&self, kind: WebhookEventType, platform: WebhookPlatform) -> bool {
        self.enabled && self.events.contains(&kind) && self.platforms.contains(&platform)
    }
}

/// Fallo de una lista de destinos: cuál es y por qué. No cita la dirección ni el secreto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebhookListError {
    /// Posición del destino en la lista, empezando por 1.
    pub position: usize,
    /// Nombre del destino, recortado a [`MAX_WEBHOOK_NAME_CHARS`] caracteres.
    pub name: String,
    /// Qué falla.
    pub error: WebhookEndpointError,
}

impl fmt::Display for WebhookListError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "destino {} («{}»): {}",
            self.position, self.name, self.error
        )
    }
}

impl Error for WebhookListError {}

/// Comprueba la lista entera: cada destino es válido y no hay identificadores ni nombres
/// repetidos. Los nombres se comparan sin distinguir mayúsculas porque `syon webhooks test` elige
/// el destino por su nombre.
pub fn validate_endpoints(endpoints: &[WebhookEndpoint]) -> Result<(), WebhookListError> {
    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    for (index, endpoint) in endpoints.iter().enumerate() {
        let fail = |error| WebhookListError {
            position: index + 1,
            name: endpoint
                .name
                .trim()
                .chars()
                .take(MAX_WEBHOOK_NAME_CHARS)
                .collect(),
            error,
        };
        endpoint.validate().map_err(fail)?;
        if !ids.insert(endpoint.id.as_str()) {
            return Err(fail(WebhookEndpointError::DuplicateId));
        }
        if !names.insert(endpoint.name.trim().to_lowercase()) {
            return Err(fail(WebhookEndpointError::DuplicateName));
        }
    }
    Ok(())
}

/// Valor de un dato de la carga. Solo hay textos y enteros sin signo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebhookValue {
    /// Texto.
    Text(String),
    /// Entero sin signo (meses, cantidades, total de seguidores).
    Number(u64),
}

/// Evento ya traducido a lo que viaja por webhook, neutral al formato de cada destino.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebhookEvent {
    /// Identificador aleatorio de 128 bits en hexadecimal; el receptor lo usa para deduplicar.
    pub id: String,
    /// Tipo de evento.
    pub kind: WebhookEventType,
    /// Origen del evento.
    pub platform: WebhookPlatform,
    /// Milisegundos Unix en que SYON recibió el evento.
    pub timestamp_ms: i64,
    /// Datos del evento, en el orden en que se muestran.
    pub data: Vec<(&'static str, WebhookValue)>,
}

impl WebhookEvent {
    /// Carril por el que entra en la cola.
    pub const fn lane(&self) -> WebhookLane {
        self.kind.lane()
    }
}

/// Resultado de un intento de entrega. Nunca incluye la dirección, el secreto ni el cuerpo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveryResponse {
    /// Estado HTTP, o `0` si no hubo respuesta (error de red o plazo).
    pub status: u16,
    /// Espera pedida por el destino con `Retry-After`, si la mandó.
    pub retry_after: Option<Duration>,
    /// Qué falló, sin datos sensibles.
    pub detail: Option<String>,
    /// Fallo que no mejora reintentando (dirección inválida).
    pub permanent: bool,
}

impl DeliveryResponse {
    /// Respuesta recibida del destino.
    pub fn received(status: u16, retry_after: Option<Duration>) -> Self {
        Self {
            status,
            retry_after,
            detail: None,
            permanent: false,
        }
    }

    /// Sin respuesta: error de red o plazo agotado.
    pub fn unreachable(detail: impl Into<String>) -> Self {
        Self {
            status: 0,
            retry_after: None,
            detail: Some(detail.into()),
            permanent: false,
        }
    }

    /// Fallo definitivo, como una dirección inválida.
    pub fn rejected(detail: impl Into<String>) -> Self {
        Self {
            status: 0,
            retry_after: None,
            detail: Some(detail.into()),
            permanent: true,
        }
    }

    /// `true` con cualquier estado 2xx.
    pub fn is_success(&self) -> bool {
        !self.permanent && (200..300).contains(&self.status)
    }

    /// `true` si conviene reintentar: sin respuesta, 408, 429 o 5xx. Los demás estados, incluidos
    /// los 3xx (no se siguen redirecciones), y los fallos permanentes no se reintentan.
    pub fn is_retryable(&self) -> bool {
        !self.permanent && !self.is_success() && matches!(self.status, 0 | 408 | 429 | 500..=599)
    }
}

/// Futuro en caja que devuelve [`WebhookSender::send`] para que el trait sea un objeto.
pub type WebhookSendFuture<'a> = Pin<Box<dyn Future<Output = DeliveryResponse> + Send + 'a>>;

/// Puerto de entrega: formatea, firma y envía un evento a un destino, una sola vez.
///
/// No reintenta ni espera entre intentos: eso es política del engine.
pub trait WebhookSender: Send + Sync {
    /// Entrega `event` a `endpoint` y devuelve cómo respondió.
    fn send<'a>(
        &'a self,
        endpoint: &'a WebhookEndpoint,
        event: &'a WebhookEvent,
    ) -> WebhookSendFuture<'a>;
}

/// Puerto de almacenamiento de los destinos.
pub trait WebhookEndpointStore: Send + Sync {
    /// Lee todos los destinos. Sin archivo, la lista está vacía. Un contenido ilegible es un
    /// error y nunca se sobrescribe.
    fn load(&self) -> Result<Vec<WebhookEndpoint>, WebhookStoreError>;

    /// Guarda la lista completa. Si falla, el contenido anterior queda intacto.
    fn save(&self, endpoints: &[WebhookEndpoint]) -> Result<(), WebhookStoreError>;
}

/// Error de un [`WebhookEndpointStore`]. Nunca incluye una dirección ni un secreto.
#[derive(Debug)]
pub enum WebhookStoreError {
    /// No se pudo leer o escribir el almacén.
    Io {
        /// Ruta del archivo afectado.
        path: PathBuf,
        /// Error del sistema operativo.
        source: io::Error,
    },
    /// El contenido existe pero no es válido.
    Invalid {
        /// Ruta del archivo afectado.
        path: PathBuf,
        /// Qué falló, sin reproducir el contenido.
        detail: String,
    },
}

impl fmt::Display for WebhookStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => {
                write!(
                    f,
                    "no se pudo acceder a los webhooks en {}: {source}",
                    path.display()
                )
            }
            Self::Invalid { path, detail } => {
                write!(f, "webhooks inválidos en {}: {detail}", path.display())
            }
        }
    }
}

impl Error for WebhookStoreError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Invalid { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn endpoint() -> WebhookEndpoint {
        WebhookEndpoint {
            id: "e1".to_owned(),
            name: "Casa".to_owned(),
            url: WebhookUrl::parse("http://192.168.1.5:8123/api/webhook/x").unwrap(),
            format: WebhookFormat::Generic,
            events: BTreeSet::from([WebhookEventType::Reward, WebhookEventType::Chat]),
            platforms: BTreeSet::from([WebhookPlatform::Kick, WebhookPlatform::Twitch]),
            secret: Some(WebhookSecret::new("s3cret").unwrap()),
            enabled: true,
        }
    }

    fn discord() -> WebhookEndpoint {
        WebhookEndpoint {
            url: WebhookUrl::parse("https://discord.com/api/webhooks/1/token").unwrap(),
            format: WebhookFormat::Discord,
            secret: None,
            ..endpoint()
        }
    }

    #[test]
    fn los_nombres_estables_se_leen_de_vuelta() {
        for kind in SUBSCRIBABLE_WEBHOOK_EVENTS
            .into_iter()
            .chain([WebhookEventType::Test])
        {
            assert_eq!(WebhookEventType::parse(kind.as_str()), Some(kind));
        }
        for platform in [
            WebhookPlatform::Kick,
            WebhookPlatform::Twitch,
            WebhookPlatform::App,
        ] {
            assert_eq!(WebhookPlatform::parse(platform.as_str()), Some(platform));
        }
        for format in [WebhookFormat::Generic, WebhookFormat::Discord] {
            assert_eq!(WebhookFormat::parse(format.as_str()), Some(format));
        }
        assert_eq!(WebhookEventType::parse("raid"), None);
        assert_eq!(WebhookEventType::parse("resub"), None);
        assert_eq!(WebhookPlatform::parse("tiktok"), None);
        assert_eq!(WebhookFormat::parse("slack"), None);
    }

    #[test]
    fn los_nombres_de_evento_son_los_de_la_tabla_del_diseno() {
        let names: Vec<_> = SUBSCRIBABLE_WEBHOOK_EVENTS
            .map(WebhookEventType::as_str)
            .to_vec();
        assert_eq!(
            names,
            [
                "subscription",
                "sub_gift",
                "follow",
                "followers",
                "reward",
                "stream_started",
                "stream_ended",
                "chat",
                "music"
            ]
        );
        assert_eq!(WebhookEventType::Test.as_str(), "test");
    }

    #[test]
    fn solo_followers_chat_y_music_son_efimeros() {
        let ephemeral: Vec<_> = SUBSCRIBABLE_WEBHOOK_EVENTS
            .into_iter()
            .filter(|kind| kind.lane() == WebhookLane::Ephemeral)
            .collect();
        assert_eq!(
            ephemeral,
            [
                WebhookEventType::Followers,
                WebhookEventType::Chat,
                WebhookEventType::Music
            ]
        );
        assert_eq!(WebhookEventType::Test.lane(), WebhookLane::Critical);
    }

    #[test]
    fn las_plataformas_del_dominio_se_traducen() {
        assert_eq!(WebhookPlatform::from(Platform::Kick), WebhookPlatform::Kick);
        assert_eq!(
            WebhookPlatform::from(Platform::Twitch),
            WebhookPlatform::Twitch
        );
    }

    #[test]
    fn la_direccion_valida_expone_su_host_en_minusculas() {
        let url = WebhookUrl::parse("  HTTPS://Example.COM:8443/a/b?c=d#e  ").unwrap();
        assert_eq!(url.host(), "example.com");
        assert!(url.is_https());
        assert_eq!(url.expose(), "HTTPS://Example.COM:8443/a/b?c=d#e");
        let ipv6 = WebhookUrl::parse("http://[::1]:8080/x").unwrap();
        assert_eq!(ipv6.host(), "::1");
        assert!(!ipv6.is_https());
        assert_eq!(WebhookUrl::parse("http://host").unwrap().host(), "host");
    }

    #[test]
    fn la_direccion_invalida_se_rechaza_sin_citarla() {
        for bad in [
            "",
            "   ",
            "example.com/x",
            "ftp://example.com",
            "https://",
            "https:///ruta",
            "https://user:pass@example.com",
            "https://example.com:0/x",
            "https://example.com:99999/x",
            "https://example.com:abc/x",
            "https://exa mple.com",
            "https://example.com/a\nb",
            "http://[::1/x",
        ] {
            let error = WebhookUrl::parse(bad).unwrap_err();
            let text = error.to_string();
            assert!(
                matches!(error, WebhookEndpointError::InvalidUrl(_)),
                "{bad}"
            );
            assert!(!text.contains("pass"), "{bad}: {text}");
        }
    }

    #[test]
    fn reconoce_los_hosts_de_discord_y_no_los_que_lo_imitan() {
        for host in [
            "https://discord.com/api/webhooks/1/t",
            "https://ptb.discord.com/api/webhooks/1/t",
            "https://DISCORDAPP.com/api/webhooks/1/t",
            "https://canary.discordapp.com/api/webhooks/1/t",
        ] {
            assert!(WebhookUrl::parse(host).unwrap().is_discord(), "{host}");
        }
        for host in [
            "https://notdiscord.com/x",
            "https://discord.com.evil.example/x",
            "https://discord.co/x",
            "http://localhost/x",
        ] {
            assert!(!WebhookUrl::parse(host).unwrap().is_discord(), "{host}");
        }
    }

    #[test]
    fn debug_no_imprime_la_direccion_ni_el_secreto() {
        let endpoint = endpoint();
        let text = format!("{endpoint:?}");
        assert!(!text.contains("/api/webhook/x"), "{text}");
        assert!(!text.contains("s3cret"), "{text}");
        assert!(text.contains("192.168.1.5"));
        let discord = format!("{:?}", discord());
        assert!(!discord.contains("token"), "{discord}");
    }

    #[test]
    fn el_secreto_vacio_se_rechaza_y_no_se_recorta() {
        assert_eq!(
            WebhookSecret::new("").unwrap_err(),
            WebhookEndpointError::EmptySecret
        );
        assert_eq!(WebhookSecret::new("  a ").unwrap().expose(), "  a ");
    }

    #[test]
    fn un_destino_completo_es_valido() {
        assert_eq!(endpoint().validate(), Ok(()));
        assert_eq!(discord().validate(), Ok(()));
    }

    #[test]
    fn un_destino_incompleto_no_es_valido() {
        let mut e = endpoint();
        e.id.clear();
        assert_eq!(e.validate(), Err(WebhookEndpointError::EmptyId));

        let mut e = endpoint();
        e.name = "   ".to_owned();
        assert_eq!(e.validate(), Err(WebhookEndpointError::EmptyName));

        let mut e = endpoint();
        e.name = "x".repeat(MAX_WEBHOOK_NAME_CHARS + 1);
        assert_eq!(e.validate(), Err(WebhookEndpointError::NameTooLong));
        e.name = "x".repeat(MAX_WEBHOOK_NAME_CHARS);
        assert_eq!(e.validate(), Ok(()));

        let mut e = endpoint();
        e.events.clear();
        assert_eq!(e.validate(), Err(WebhookEndpointError::NoEvents));

        let mut e = endpoint();
        e.events.insert(WebhookEventType::Test);
        assert_eq!(e.validate(), Err(WebhookEndpointError::TestNotSubscribable));

        let mut e = endpoint();
        e.platforms.clear();
        assert_eq!(e.validate(), Err(WebhookEndpointError::NoPlatforms));
    }

    #[test]
    fn discord_exige_https_y_no_se_firma() {
        let mut e = discord();
        e.url = WebhookUrl::parse("http://discord.com/api/webhooks/1/t").unwrap();
        assert_eq!(e.validate(), Err(WebhookEndpointError::DiscordNeedsHttps));

        let mut e = discord();
        e.url = WebhookUrl::parse("http://example.com/hook").unwrap();
        assert_eq!(e.validate(), Err(WebhookEndpointError::DiscordNeedsHttps));

        let mut e = endpoint();
        e.url = WebhookUrl::parse("http://discord.com/api/webhooks/1/t").unwrap();
        assert_eq!(e.validate(), Err(WebhookEndpointError::DiscordNeedsHttps));

        let mut e = discord();
        e.secret = Some(WebhookSecret::new("x").unwrap());
        assert_eq!(e.validate(), Err(WebhookEndpointError::DiscordHasNoSecret));
    }

    #[test]
    fn un_destino_http_local_que_no_es_discord_es_valido() {
        let e = endpoint();
        assert!(!e.url.is_https());
        assert_eq!(e.validate(), Ok(()));
    }

    #[test]
    fn una_lista_valida_no_repite_identificadores_ni_nombres() {
        let mut second = endpoint();
        second.id = "e2".to_owned();
        second.name = "Discord".to_owned();
        assert_eq!(validate_endpoints(&[]), Ok(()));
        assert_eq!(validate_endpoints(&[endpoint(), second.clone()]), Ok(()));

        let mut same_id = second.clone();
        same_id.id = "e1".to_owned();
        let error = validate_endpoints(&[endpoint(), same_id]).unwrap_err();
        assert_eq!(error.position, 2);
        assert_eq!(error.error, WebhookEndpointError::DuplicateId);

        let mut same_name = second;
        same_name.name = "  CASA ".to_owned();
        let error = validate_endpoints(&[endpoint(), same_name]).unwrap_err();
        assert_eq!(error.position, 2);
        assert_eq!(error.error, WebhookEndpointError::DuplicateName);
    }

    #[test]
    fn el_error_de_lista_dice_cual_es_sin_citar_la_direccion() {
        let mut bad = endpoint();
        bad.events.clear();
        let error = validate_endpoints(&[endpoint(), bad]).unwrap_err();
        assert_eq!(error.position, 2);
        assert_eq!(
            error.to_string(),
            "destino 2 («Casa»): hay que elegir al menos un evento"
        );

        let mut long = endpoint();
        long.name = "x".repeat(MAX_WEBHOOK_NAME_CHARS + 20);
        let error = validate_endpoints(&[long]).unwrap_err();
        assert_eq!(error.name.chars().count(), MAX_WEBHOOK_NAME_CHARS);
    }

    #[test]
    fn solo_acepta_lo_que_pidio_estando_activo() {
        let mut e = endpoint();
        assert!(e.accepts(WebhookEventType::Reward, WebhookPlatform::Kick));
        assert!(e.accepts(WebhookEventType::Chat, WebhookPlatform::Twitch));
        assert!(!e.accepts(WebhookEventType::Follow, WebhookPlatform::Kick));
        assert!(!e.accepts(WebhookEventType::Reward, WebhookPlatform::App));
        e.enabled = false;
        assert!(!e.accepts(WebhookEventType::Reward, WebhookPlatform::Kick));
    }

    #[test]
    fn la_respuesta_se_clasifica_para_reintentar() {
        let retry = |status| DeliveryResponse::received(status, None).is_retryable();
        for status in [408, 429, 500, 502, 503, 599] {
            assert!(retry(status), "{status}");
        }
        for status in [200, 204, 299, 301, 302, 400, 401, 403, 404, 410, 422] {
            assert!(!retry(status), "{status}");
        }
        assert!(DeliveryResponse::unreachable("plazo agotado").is_retryable());
        assert!(!DeliveryResponse::rejected("dirección inválida").is_retryable());
    }

    #[test]
    fn solo_los_2xx_son_exito() {
        for status in [200, 201, 204, 299] {
            assert!(
                DeliveryResponse::received(status, None).is_success(),
                "{status}"
            );
        }
        for status in [0, 199, 300, 404, 500] {
            assert!(
                !DeliveryResponse::received(status, None).is_success(),
                "{status}"
            );
        }
        assert!(!DeliveryResponse::unreachable("x").is_success());
        assert!(!DeliveryResponse::rejected("x").is_success());
    }

    #[test]
    fn el_retry_after_se_conserva() {
        let response = DeliveryResponse::received(429, Some(Duration::from_secs(7)));
        assert_eq!(response.retry_after, Some(Duration::from_secs(7)));
        assert!(response.is_retryable());
    }

    #[test]
    fn el_evento_toma_el_carril_de_su_tipo() {
        let event = |kind| WebhookEvent {
            id: "a".repeat(32),
            kind,
            platform: WebhookPlatform::Kick,
            timestamp_ms: 1,
            data: vec![("username", WebhookValue::Text("ana".to_owned()))],
        };
        assert_eq!(event(WebhookEventType::Chat).lane(), WebhookLane::Ephemeral);
        assert_eq!(
            event(WebhookEventType::Reward).lane(),
            WebhookLane::Critical
        );
    }

    #[test]
    fn los_errores_de_destino_se_muestran_sin_datos_sensibles() {
        let text = WebhookEndpointError::InvalidUrl("falta el host").to_string();
        assert_eq!(text, "dirección no válida: falta el host");
    }

    struct EchoSender;

    impl WebhookSender for EchoSender {
        fn send<'a>(
            &'a self,
            endpoint: &'a WebhookEndpoint,
            event: &'a WebhookEvent,
        ) -> WebhookSendFuture<'a> {
            let status = if endpoint.accepts(event.kind, event.platform) {
                204
            } else {
                404
            };
            Box::pin(async move { DeliveryResponse::received(status, None) })
        }
    }

    #[test]
    fn los_puertos_se_pueden_usar_como_objeto() {
        fn assert_object(_: &dyn WebhookSender) {}
        fn assert_store(_: &dyn WebhookEndpointStore) {}
        let _ = assert_store;
        assert_object(&EchoSender);
    }
}
