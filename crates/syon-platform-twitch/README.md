# syon-platform-twitch

Adaptador de Twitch (F2, [diseño 002](../../docs/designs/002-plataformas-kick-twitch.md)). Gestiona el
inicio de sesión OAuth, ofrece un cliente mínimo de la API de Helix, traduce los eventos de EventSub y
mantiene la conexión por WebSocket. Sigue la estructura de
[`syon-platform-kick`](../syon-platform-kick/README.md), del que no depende.

## Cómo se conecta

Twitch usa tres servicios: `id.twitch.tv` para la sesión, Helix para crear suscripciones y enviar mensajes, y EventSub por WebSocket para recibir los eventos.

### Piezas

```mermaid
flowchart LR
    subgraph twitch["Twitch"]
        oid["id.twitch.tv<br/>OAuth y validate"]:::ext
        helix["API Helix<br/>suscripciones · POST /chat/messages"]:::ext
        ws["EventSub<br/>wss://eventsub.wss.twitch.tv/ws"]:::ext
    end
    subgraph crate["syon-platform-twitch"]
        oc["OAuthClient"]:::adp
        tm["TokenManager"]:::adp
        api["TwitchApi"]:::adp
        conn["TwitchConnector"]:::adp
        ev["event_from_notification"]:::adp
        sender["TwitchChatSender"]:::adp
    end
    store["CredentialStore<br/>syon-app"]:::app
    sink["EventSink<br/>syon-app"]:::app
    tm --> oc
    oc -->|"código de autorización y renovación"| oid
    tm -->|"load · save · clear"| store
    conn --> tm
    conn --> api
    api -->|"validate"| oid
    api -->|"create_subscription · list_subscriptions"| helix
    conn <-->|"keepalive, notificaciones y session_reconnect"| ws
    conn -->|"traduce"| ev
    conn -->|"publish"| sink
    sender --> tm
    sender -->|"POST /chat/messages"| helix

    classDef dom fill:#e9d8fd,stroke:#6b46c1,color:#1a202c
    classDef app fill:#bee3f8,stroke:#2b6cb0,color:#1a202c
    classDef adp fill:#c6f6d5,stroke:#2f855a,color:#1a202c
    classDef eng fill:#feebc8,stroke:#c05621,color:#1a202c
    classDef bin fill:#e2e8f0,stroke:#4a5568,color:#1a202c
    classDef ext fill:#fed7d7,stroke:#c53030,color:#1a202c
    classDef todo fill:#f7fafc,stroke:#718096,color:#1a202c,stroke-dasharray:5 5
```

### Conexión a EventSub

```mermaid
sequenceDiagram
    autonumber
    participant C as TwitchConnector
    participant T as TokenManager
    participant I as id.twitch.tv
    participant W as EventSub (WebSocket)
    participant H as API Helix
    participant S as EventSink
    C->>T: access_token()
    C->>I: validate(token)
    I-->>C: quién autorizó y sus permisos (user_id del canal)
    C->>W: abre la conexión
    W-->>C: bienvenida con el session_id
    loop las ocho suscripciones
        C->>H: create_subscription(token, petición, session_id)
        H-->>C: cost, total_cost y max_total_cost
    end
    W-->>C: notification
    C->>C: event_from_notification
    C->>S: publish(Event de Twitch)
    Note over C,W: keepalive más 5 s de margen. Con session_reconnect abre la conexión nueva antes de soltar la vieja
    Note over C,H: ante un 401 renueva el token y reintenta una vez
```

Colores: morado, dominio · azul, puertos de `syon-app` · verde, adaptadores · naranja, engine · gris, binario · rojo, sistemas externos. Línea discontinua: relación que aún no existe o que solo implementa un puerto.


## Qué hace

### Eventos

- `event_from_notification(&Value)` interpreta un mensaje `notification` de EventSub y devuelve un
  `syon_domain::EventKind`, o `None` si el mensaje no es una notificación (bienvenida, keepalive...) o
  si no debe publicarse.
- Traduce las ocho suscripciones: `channel.chat.message` (`Chat`), `channel.chat.message_delete`
  (`ChatMessageDeleted`), `channel.ban` (`UserBanned`), `channel.chat.notification` (`Subscription` y
  `GiftedSubs`), `channel.channel_points_custom_reward_redemption.add` (`RewardRedeemed`),
  `channel.follow` (`Followed`) y `stream.online` y `stream.offline` (`StreamStarted` y `StreamEnded`).
- Detalles de la traducción: una suscripción nueva cuenta un mes y una renovación sus meses
  acumulados; un regalo a la comunidad cuenta su total y las suscripciones sueltas dentro de él no se
  repiten (`None`); un regalo anónimo usa el nombre `Anónimo`; `stream.online` no trae título.
- Todo campo se lee de forma tolerante ([ADR-0013](../../docs/adr/0013-json-tolerante-en-adaptadores.md)).
  Un evento desconocido o con campos obligatorios ausentes llega como `EventKind::Unknown { name }`,
  con el nombre de la suscripción (y `:tipo_de_aviso` en los avisos de chat), sin su contenido.
- En los mensajes de chat conserva `chatter_user_id`, deriva broadcaster, moderator, VIP y suscriptor
  de los ids y `badges[].set_id`, y compara el autor con el usuario EventSub para marcar los ecos
  propios.

### OAuth ([ADR-0016](../../docs/adr/0016-oauth-y-api-de-twitch.md))

- `OAuthClient` inicia sesión con el flujo de código de autorización y un callback local
  (`http://localhost:8081/auth/callback` por defecto), y renueva tokens. No guarda nada y no abre el
  navegador: entrega el enlace a quien llama (`on_url`).
- `TokenManager` deja lista una sesión: reutiliza las credenciales guardadas, las renueva si van a
  vencer (margen de 60 s) o inicia sesión de nuevo si no hay, faltan permisos o la renovación falla.
  Persiste solo por el puerto `CredentialStore`. `force_refresh` renueva a la fuerza ante un 401.
- Pide desde el primer inicio de sesión los permisos de lectura de las ocho suscripciones
  (`user:read:chat`, `channel:moderate`, `channel:read:redemptions`, `moderator:read:followers`) y el de
  escritura de chat (`user:write:chat`).
- Los errores (`OAuthError`) nunca incluyen tokens, el `client_secret` ni el contenido de una respuesta
  ilegible; `TwitchAppConfig` implementa `Debug` sin el secreto.

### Conexión a EventSub ([ADR-0017](../../docs/adr/0017-conexion-a-eventsub-de-twitch.md))

- `TwitchConnector::start(handle, tokens, sumidero)` abre `wss://eventsub.wss.twitch.tv/ws` en el
  runtime del engine, crea las ocho suscripciones con el `session_id` de la bienvenida y publica
  `Event { platform: Twitch, .. }` en el `EventSink`. Implementa `PlatformConnector`: `status()` y
  `stop()`; soltarlo también lo detiene. Recibe un `TokenManager` con la sesión ya iniciada.
- Atiende los keepalive (plazo anunciado por Twitch más 5 s de margen) y, ante `session_reconnect`,
  abre la conexión nueva antes de soltar la vieja, vaciando lo que esta traiga, sin volver a suscribir.
- Reconecta sola con espera creciente (1 s a 30 s, `Backoff` de `syon-app`) ante un cierre, un error, el
  silencio o una suscripción cancelada. La espera solo vuelve a 1 s tras una conexión de al menos
  30 s. El estado pasa por `Connecting`, `Connected`,
  `Reconnecting { attempt }` y `Disconnected`.
- Lee `cost` de cada suscripción y registra al arrancar el total y el límite de la aplicación; lo que
  Twitch no informa se muestra como `?`. Una suscripción que falla se registra y las demás siguen.
- Si Twitch responde 401, renueva el token y reintenta una vez. Descarta las notificaciones repetidas
  por su `message_id`.

### Suscripciones

- `SUBSCRIPTIONS` lista las ocho suscripciones con su versión y el permiso que exige cada una, y
  `subscription_requests(user_id)` arma sus peticiones para un canal propio: `broadcaster_user_id` en
  todas, más `user_id` en las de chat y `moderator_user_id` en `channel.follow` (v2).

### Cliente de la API ([ADR-0016](../../docs/adr/0016-oauth-y-api-de-twitch.md))

- `TwitchApi` hace solo tres cosas, y no guarda tokens (cada llamada recibe el suyo, con las cabeceras
  `Authorization` y `Client-Id`):
  - `validate(token)` consulta `https://id.twitch.tv/oauth2/validate` y devuelve quién autorizó y sus
    permisos. El `user_id` es el id del canal que se escucha.
  - `create_subscription(token, petición, session_id)` crea una suscripción de EventSub por WebSocket y
    devuelve `cost`, `total_cost` y `max_total_cost` tal como los entrega Twitch (`None` si faltan).
  - `list_subscriptions(token, cursor)` lista una página de suscripciones con su estado y coste.
- Un 401 es `ApiError::Unauthorized`, para que quien llama renueve el token y reintente. Ningún error
  incluye el token ni el contenido de una respuesta ilegible.

## Qué no hace

- No lee `.env`, el entorno ni los ajustes: `TwitchAppConfig` llega por constructor. De dónde sale el
  `client_secret` lo decide el autor y va incrustado en el binario
  ([ADR-0018](../../docs/adr/0018-credenciales-de-aplicacion-incrustadas.md)).
- No abre el navegador ni crea el runtime del engine: recibe el `Handle` y el `EventSink`. No está
  conectado al engine: lo cablea el [diseño 003](../../docs/designs/003-arranque-de-plataformas-y-binario.md).
- No envía mensajes ni modera (F3). No consulta otros canales: solo resuelve el del usuario que inició
  sesión.
- Los endpoints, el formato de las respuestas, los mensajes de EventSub y los permisos salen de la
  documentación de Twitch y no se han contrastado en vivo; el OAuth, la API y EventSub se prueban con servidores HTTP y
  WebSocket locales falsos. El `cost` real, los campos de `stream.online` y `stream.offline` y el permiso
  `moderator:read:followers` están sin contrastar (ver los ADR).

## API pública

| Elemento | Para qué sirve |
|----------|----------------|
| `event_from_notification(&Value)` | Traduce una notificación de EventSub a un `EventKind` |
| `TwitchAppConfig::new(client_id, client_secret)` | Datos de la aplicación de Twitch, con callback y permisos por defecto |
| `OAuthClient::new(config)` | Cliente OAuth: `login(on_url)`, `refresh(&credenciales)` y `client_id()` |
| `TokenManager::start(oauth, almacén, on_url)` | Deja lista la sesión; devuelve su `Source` |
| `TokenManager::access_token()` / `force_refresh()` / `client_id()` | Token vigente, renovado si hace falta |
| `TwitchConnector::start(&Handle, Arc<TokenManager>, Arc<dyn EventSink>)` | Abre EventSub y lo mantiene; `PlatformConnector` |
| `SUBSCRIPTIONS` / `subscription_requests(user_id)` | Las ocho suscripciones y sus peticiones |
| `TwitchApi::new(client_id)` | Cliente de Helix: `validate`, `create_subscription` y `list_subscriptions` |
| `TokenInfo`, `SubscriptionRequest`, `CreatedSubscription`, `SubscriptionList` | Datos que entran y salen de la API |
| `OAuthError` / `ApiError` / `ConnectError` | Fallos tipados del inicio de sesión, de la API y de la preparación del conector |
| `DEFAULT_REDIRECT_URI` / `DEFAULT_SCOPES` | Callback y permisos por defecto |

Dependencias: `syon-app`, `syon-domain`, `serde`, `serde_json`, `reqwest`, `base64`, `rand`,
`tokio-tungstenite`, `futures-util`, `log` y `tokio`.
