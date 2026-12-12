# syon-platform-kick

Adaptador de Kick (F2, [diseño 002](../../docs/designs/002-plataformas-kick-twitch.md)). Mantiene la
conexión al feed en tiempo real, traduce lo que entrega a eventos del dominio y gestiona el inicio de
sesión OAuth. Reúne las capacidades migradas de `events.rs`, `oauth.rs` y `realtime.rs` del prototipo
histórico `kick-console` ([WT-0.1.0_01](../../docs/walkthroughs/WT-0.1.0_01.md)).

## Cómo se conecta

Dos caminos: el feed en tiempo real, que entra como eventos del dominio, y la sesión OAuth, que sirve para enviar mensajes y para saber quién es la cuenta propia.

### Eventos, envío y sesión

```mermaid
flowchart LR
    subgraph kick["Kick"]
        ids["kick.com/api/v2/channels<br/>ids del canal"]:::ext
        feed["Feed en tiempo real<br/>Centrifugo por WebSocket"]:::ext
        api["API pública<br/>POST /chat · GET /users"]:::ext
    end
    subgraph crate["syon-platform-kick"]
        channel["KickChannel"]:::adp
        conn["KickConnector"]:::adp
        ev["event_from_publication"]:::adp
        sender["KickChatSender"]:::adp
        own["resolve_own_user_id<br/>llena OwnUserId"]:::adp
        tm["TokenManager"]:::adp
    end
    sink["EventSink<br/>syon-app"]:::app
    conn --> channel
    channel -->|"consulta, salvo que los ajustes traigan los ids"| ids
    conn -->|"invitado, cuatro feeds del canal"| feed
    feed -->|"publicaciones"| conn
    conn -->|"traduce"| ev
    conn -->|"publish"| sink
    sender -->|"POST /chat"| api
    own -->|"GET /users"| api
    sender --> tm
    own --> tm

    classDef dom fill:#e9d8fd,stroke:#6b46c1,color:#1a202c
    classDef app fill:#bee3f8,stroke:#2b6cb0,color:#1a202c
    classDef adp fill:#c6f6d5,stroke:#2f855a,color:#1a202c
    classDef eng fill:#feebc8,stroke:#c05621,color:#1a202c
    classDef bin fill:#e2e8f0,stroke:#4a5568,color:#1a202c
    classDef ext fill:#fed7d7,stroke:#c53030,color:#1a202c
    classDef todo fill:#f7fafc,stroke:#718096,color:#1a202c,stroke-dasharray:5 5
```

### Inicio de sesión (OAuth 2.1 con PKCE)

```mermaid
sequenceDiagram
    autonumber
    participant Q as Quien llama
    participant P as Persona en el navegador
    participant TM as TokenManager
    participant S as CredentialStore
    participant O as OAuthClient
    participant K as id.kick.com
    Q->>TM: start(oauth, almacén, on_url)
    TM->>S: load(Kick)
    alt credenciales vigentes y con todos los permisos
        S-->>TM: credenciales
    else a punto de vencer (margen de 60 s)
        TM->>O: refresh(credenciales)
        O->>K: renueva con el refresh_token
        K-->>O: tokens nuevos
        O-->>TM: credenciales
        TM->>S: save(Kick)
    else no hay, faltan permisos o falla la renovación
        TM->>O: login(on_url)
        O-->>Q: on_url con el enlace de autorización
        Q-->>P: entrega el enlace
        P->>K: autoriza
        K-->>O: código en el callback local
        O->>K: canjea el código con el code_verifier
        K-->>O: tokens
        O-->>TM: credenciales
        TM->>S: save(Kick)
    end
    TM-->>Q: sesión lista
    Note over TM: ante un 401, force_refresh renueva a la fuerza
```

Colores: morado, dominio · azul, puertos de `syon-app` · verde, adaptadores · naranja, engine · gris, binario · rojo, sistemas externos. Línea discontinua: relación que aún no existe o que solo implementa un puerto.


## Qué hace

### Eventos

- `event_from_publication(publicación, recibido_en)` interpreta una publicación del feed
  (`push.pub`) y devuelve un `syon_domain::EventKind`, o `None` si no trae el nombre de un evento.
- Traduce chat, borrado de mensaje, ban o timeout, suscripción, regalo de suscripciones, recompensa
  canjeada, total de seguidores y directo iniciado o terminado. El total de seguidores llega como
  `FollowersUpdated` o como el progreso de una meta de seguidores que cuenta desde la creación del canal
  (`GoalProgressUpdateEvent`); las demás metas no se traducen.
- El dato interno puede ser un objeto JSON o una cadena con JSON; el nombre del evento se acepta con
  o sin espacio de nombres (`App\Events\…`).
- Todo campo se lee de forma tolerante. Un evento desconocido, con campos obligatorios ausentes o con
  un contenido que no es JSON llega como `EventKind::Unknown { name }`, sin su contenido original.
- El chat conserva el id del mensaje, que el prototipo descartaba. Si el feed no trae el id se fabrica
  uno (`autor@milisegundos#n`, con un contador del proceso para que dos mensajes del mismo autor en el mismo
  milisegundo no compartan id) para no perder el mensaje, y un borrado posterior no lo encontrará.
- Si la publicación incluye `sender.user_id` (o `sender.id`, que es lo que manda el feed, confirmado en vivo el 2026-11-28) e `identity.badges[].type`, conserva el id de autor y
  reconoce `broadcaster`, `moderator`, `vip` y `subscriber`. El WebSocket actual no tiene contrato
  oficial; los campos ausentes quedan desconocidos o falsos y no autorizan comandos privilegiados.
- `ChatMessage::is_self` compara el autor con el id de la cuenta que autorizó la sesión
  ([diseño 007](../../docs/designs/007-identidad-propia-de-kick.md)): `KickChannel::own_user_id` es una celda
  compartida (`OwnUserId`) que `resolve_own_user_id` rellena en segundo plano con `GET /users` (hasta 5
  intentos y un refresco de token ante un 401). Mientras esté vacía, `is_self` es `None`.

### Feed en tiempo real ([ADR-0015](../../docs/adr/0015-conexion-al-feed-de-kick.md))

- `KickConnector::start(handle, canal, sumidero)` abre el feed no oficial de Kick (Centrifugo por
  WebSocket) en el runtime del engine y publica `Event { platform: Kick, .. }` en el `EventSink`.
  Implementa `PlatformConnector`: `status()` y `stop()`; soltarlo también lo detiene.
- Se conecta como invitado con un token temporal de Kick y se suscribe a cuatro feeds del canal
  (chat y moderación, regalos y recompensas, estado del directo y Kicks). No usa el OAuth. Si Kick rechaza
  el feed del chat reconecta; si rechaza otro, solo avisa en el registro.
- Reconecta sola con espera creciente (1 s a 30 s, `Backoff` de `syon-app`) ante un cierre, un error de
  red o si el servidor calla más de dos pings más 5 s. Un cierre terminal de Centrifugo espera al menos
  5 s. La espera solo vuelve a 1 s tras una conexión de al menos 30 s, y abrir el WebSocket tiene un
  plazo de 15 s y escribir en él, uno de 10 s. El estado pasa por `Connecting`, `Connected`, `Reconnecting { attempt }` y `Disconnected`.
- `KickChannel::new("slug")` consulta los ids del canal a Kick. Con `id` y `chatroom_id` indicados la
  conexión no depende de esa consulta (Kick a veces responde 403): se usan tal cual, pero se pregunta una
  vez al arrancar y se avisa en el registro si no coinciden con los de Kick, sin corregirlos.
  Las peticiones HTTP del conector llevan un `User-Agent` de navegador: Kick está detrás de Cloudflare, que
  responde 403 a las que llegan sin uno y dejaba la conexión sin poder resolver el canal.

### OAuth 2.1 ([ADR-0014](../../docs/adr/0014-oauth-de-kick.md))

- `OAuthClient` inicia sesión con PKCE S256 y un callback local, y renueva tokens. No guarda nada.
- `TokenManager` deja lista una sesión: reutiliza las credenciales guardadas, las renueva si van a
  vencer (margen de 60 s) o inicia sesión de nuevo si no hay, faltan permisos o la renovación falla.
  Persiste solo por el puerto `CredentialStore`. `force_refresh` renueva a la fuerza ante un 401.
- Pide `user:read`, `channel:read` y `chat:write` desde el primer inicio de sesión.
- Los errores (`OAuthError`) nunca incluyen tokens, el `client_secret` ni el contenido de una respuesta
  ilegible; `KickAppConfig` implementa `Debug` sin el secreto.

## Qué no hace

- No crea el runtime ni el cliente de las plataformas del engine: recibe el `Handle` y el `EventSink`.
- No conserva el contenido de un evento que no entiende: lo descarta o lo entrega como `Unknown`.
- No lee `.env`, el entorno ni los ajustes: `KickAppConfig` llega por constructor.
- No lee el reloj en los eventos: quien llama pasa la hora de recepción.
- No abre el navegador: entrega el enlace a quien llama (`on_url`).
- No envía mensajes ni llama a la API pública todavía (F3).
- Los nombres de campo del feed, los endpoints de `kick.com` y de `id.kick.com` salen del prototipo y no
  se han contrastado en vivo; el feed y el OAuth se prueban con servidores locales falsos.

## API pública

| Elemento | Para qué sirve |
|----------|----------------|
| `event_from_publication(&Value, Timestamp)` | Traduce una publicación del feed a un `EventKind` |
| `KickConnector::start(&Handle, KickChannel, Arc<dyn EventSink>)` | Abre el feed y lo mantiene; `PlatformConnector` |
| `KickChannel::new(slug)` | Canal que se escucha, con ids opcionales |
| `KickAppConfig::new(client_id, client_secret)` | Datos de la aplicación de Kick, con callback y permisos por defecto |
| `OAuthClient::new(config)` | Cliente OAuth: `login(on_url)` y `refresh(&credenciales)` |
| `TokenManager::start(oauth, almacén, on_url)` | Deja lista la sesión; devuelve su `Source` |
| `TokenManager::access_token()` / `force_refresh()` | Token vigente, renovado si hace falta |
| `OAuthError` / `ConnectError` | Fallos tipados del inicio de sesión y de la preparación del feed |

Dependencias: `syon-app`, `syon-domain`, `serde`, `serde_json`, `reqwest`, `sha2`, `base64`, `rand`,
`tokio-tungstenite`, `futures-util`, `log` y `tokio`.
