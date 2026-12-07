# Diseño 014: webhooks salientes (F8)

- Estado: Implementado el 2026-12-05 (aceptado por el autor ese día con D1 a D7 tal como se recomendaban); contrastado con Discord y con un receptor propio el 2026-12-06 (P60 y P63); el resto del contraste en vivo está en P68
- Fase: F8
- Fecha: 2026-12-04
- Origen: fase F8 del [roadmap](../roadmap.md). El autor dio por cerrada F6 el 2026-12-04 y pidió seguir con F8. La
  paridad sale del código de MiniKick (`e4d7502`, el mismo que usaron los diseños 009 y 011): su servicio de entrega
  de webhooks y su nota de concepto `concepts_brief.md`. No se copia código.

## 1. Objetivo y alcance

Paridad con la fila «Webhooks salientes» de la [paridad](../requirements/paridad.md): SYON avisa por HTTP a sistemas
externos (un canal de Discord, Home Assistant, Node-RED o un servicio propio) cuando ocurre algo en el directo, y
entrega con reintentos sin frenar al resto de la aplicación.

**Dentro:**

- Destinos configurables por el streamer: nombre, dirección, formato (JSON genérico o inserción de Discord), qué
  eventos y de qué plataformas recibe, secreto de firma opcional e interruptor.
- Una entrega saliente por evento y destino, con firma HMAC-SHA256 en los destinos genéricos.
- Cola acotada con dos carriles (eventos críticos y efímeros), reintentos con retroceso aleatorio, respeto de
  `Retry-After` y pausa por destino.
- Un envío de prueba por destino y el subcomando `syon webhooks` para gestionarlos sin interfaz.
- Que ninguna dirección ni secreto llegue al registro.

**Fuera:**

- Un receptor entrante o un servidor local para webhooks: no encaja en una aplicación de escritorio (mismo motivo que
  en el [diseño 002](002-plataformas-kick-twitch.md) y [ADR-0015](../adr/0015-conexion-al-feed-de-kick.md)).
- Una cola en disco: un reinicio pierde lo que esté pendiente, como en MiniKick.
- Plantillas de carga personalizables y filtros por el contenido del texto.
- La pantalla de gestión, que llega con F9, y los eventos que el dominio todavía no modela (sección 3).

## 2. Qué hace MiniKick

| Pieza | Qué hace |
|-------|----------|
| Destinos | `WebhookEndpointConfig`: id, nombre, dirección, formato (`generic` o `discord`), eventos, plataformas (`kick`, `twitch`, `app`), secreto HMAC e interruptor. Guardar exige al menos un evento y una plataforma. La dirección y el secreto se guardan cifrados |
| Tipos de evento | `subscription`, `resub`, `sub_gift`, `cheer`, `follow`, `raid`, `reward`, `goal`, `command`, `music` y `chat`; más `test` para el envío de prueba. Críticos: todos menos `goal`, `command`, `music` y `chat` |
| Carga genérica | Sobre `{schema_version: 1, id, type, platform, timestamp, data}` en JSON |
| Carga de Discord | Una inserción con título y color por tipo, campos (plataforma, cantidad, nivel, artista, estado), descripción de hasta 2000 caracteres y `allowed_mentions: {parse: []}` para que un mensaje del chat no mencione a nadie. Sin firma |
| Cabeceras | `X-MiniKick-Event-Id`, `X-MiniKick-Timestamp` (milisegundos) y, con secreto, `X-MiniKick-Signature-256`: HMAC-SHA256 de `"<timestamp>." + cuerpo`, en hexadecimal |
| Transporte | `POST`, sin seguir redirecciones, 3 s para conectar y 5 s en total. Una dirección debe ser `http` o `https`; Discord exige `https` |
| Reintentos | Se reintenta con estado 0 (error de red o plazo), 408, 429 y 5xx. El resto de respuestas, y una dirección inválida, no se reintentan. Cuatro intentos en total; espera `random(0, min(30 s, 2^intento))`, o el `Retry-After` con tope de 30 s |
| Cola | Un trabajador y 1000 pendientes. Los efímeros (`chat`, `command`, `music`, `goal`) se descartan al llegar al 80 %; los críticos, al 100 %. Un 429 o un fallo pausa solo a ese destino |
| Registro | Enmascara la parte secreta de las direcciones de Discord |

**Lo que no conviene copiar:** que un destino lento retrase a los demás (un solo trabajador que entrega en serie), y
un almacén de secretos cifrado con un servicio que SYON no tiene (sección 8).

## 3. Punto de partida en SYON

- El bus ya entrega `Event` a quien se suscriba con una cola acotada y nunca bloquea a las plataformas
  ([ADR-0007](../adr/0007-bus-de-eventos.md)); un consumidor lento pierde sus propios eventos y queda contado.
- `syon-domain` ya modela `Chat`, `Subscription { months }`, `GiftedSubs { count }`, `RewardRedeemed`, `Followed`,
  `FollowersUpdated`, `StreamStarted` y `StreamEnded`. **No modela** `cheer`, `raid`, `goal` ni `command`, y el autor
  decidió el 2026-11-30 que F6 no tendría alertas de raids. La música sale de F7, no del bus.
- `reqwest`, `serde_json`, `sha2` y `rand` ya están en el árbol. `hmac` no es dependencia directa.
- `syon-storage-credentials` ya guarda secretos en TOML con permisos `0600` en Unix y escritura atómica
  ([ADR-0012](../adr/0012-almacen-de-credenciales.md)); en Windows solo está documentado (P21).
- `Engine::reload_rewards` ya permite recargar en caliente desde la TUI; F8 sigue ese camino.

## 4. Arquitectura

```mermaid
flowchart LR
    plat["Plataformas"]:::ext -->|"Event"| bus["Bus de eventos"]:::eng
    bus -->|"cola del consumidor webhooks"| disp["Despachador del engine"]:::eng
    music["Música (F7)"]:::eng -.->|"evento music"| disp
    disp -->|"WebhookEvent por destino"| worker["Trabajador de entrega: carriles, reintentos, pausas"]:::eng
    store["webhooks.toml (0600)"]:::adp -->|"WebhookEndpointStore"| disp
    worker -->|"puerto WebhookSender"| adapter["syon-webhook-reqwest: formato, firma, POST"]:::adp
    adapter --> dest["Discord, Home Assistant, Node-RED…"]:::ext

    classDef app fill:#bee3f8,stroke:#2b6cb0,color:#1a202c
    classDef adp fill:#c6f6d5,stroke:#2f855a,color:#1a202c
    classDef eng fill:#feebc8,stroke:#c05621,color:#1a202c
    classDef ext fill:#fed7d7,stroke:#c53030,color:#1a202c
```

Por capas, respetando `syon-engine → adaptadores → syon-app → syon-domain`:

- **`syon-app`** (sin dependencias externas nuevas): `webhooks.rs` con `WebhookEndpoint` (la dirección y el secreto en
  tipos con `Debug` escrito a mano), `WebhookEventType`, `WebhookEvent` con sus datos como pares clave-valor tipados,
  `DeliveryResponse` con su regla de reintento (sección 7), y dos puertos: `WebhookSender` (entregar un evento a un
  destino y devolver la respuesta) y `WebhookEndpointStore` (leer y guardar los destinos).
- **`syon-webhook-reqwest`** (adaptador nuevo; el prefijo `syon-webhook-` ya lo reconoce `arch-check`): formatea la
  carga, firma, valida la dirección y hace el `POST`. Aquí viven `reqwest`, `serde_json`, `sha2` y `hmac`, y es el único
  lugar que sabe qué es Discord.
- **`syon-storage-credentials`**: un segundo archivo, `webhooks.toml`, junto a `credentials.toml`, con el mismo
  escritor atómico y los mismos permisos (D2).
- **`syon-engine`**: `webhooks.rs` con la traducción `Event` → `WebhookEvent`, el despachador (un consumidor del bus
  llamado `webhooks`) y el trabajador de entrega; arranque en `Engine::start`, `Engine::reload_webhooks` y la
  ampliación del redactor.
- **`syon`**: `syon webhooks …` y, si el autor lo quiere, `/webhooks` en la TUI (D7).

## 5. Eventos y cargas

Tipos de la v1, con su carril. Los datos son los que lleva `data` en la carga genérica; `platform` es `kick`, `twitch`
o `app` (lo que no viene de una plataforma: la música y la prueba).

| Tipo | Sale de | `data` | Carril |
|------|---------|--------|--------|
| `subscription` | `Subscription` | `username`, `months` | crítico |
| `sub_gift` | `GiftedSubs` | `username` (quien regala), `count` | crítico |
| `follow` | `Followed` | `username` | crítico |
| `followers` | `FollowersUpdated` | `count` (el total) | efímero |
| `reward` | `RewardRedeemed` | `username`, `title`, `message` (el texto escrito, si lo hay) | crítico |
| `stream_started` | `StreamStarted` | `title` (si lo hay) | crítico |
| `stream_ended` | `StreamEnded` | vacío | crítico |
| `chat` | `Chat` | `username`, `message`, `message_id` | efímero |
| `music` | F7, cuando cambie la canción | `title`, `artist` | efímero |
| `test` | el envío de prueba | `username` = `SYON`, `message` = `Test ping` | no entra en cola |

Notas de diseño, que son decisiones (D3):

- **Una sola `subscription` con `months`**, sin `resub`. MiniKick distingue las dos; decidir aquí que `months > 1` es
  una renovación sería una suposición sobre el dato de cada plataforma.
- **`followers` sustituye al `goal` de Kick.** En Kick el seguidor llega como el total de la meta de seguidores
  (P23), no como un aviso por persona, así que sin `followers` un destino de Kick nunca vería «seguidor». El resto de
  las metas de Kick no se modelan.
- **Sin `cheer`, `raid`, `goal` ni `command` en la v1.** Para que existan, primero tienen que existir en el dominio y
  en los adaptadores de las plataformas; cada uno se abre como pendiente propio cuando el autor los quiera (P7 ya
  recoge los eventos de plataforma que faltan por ver).
- `stream_started` y `stream_ended` no están en MiniKick; salen del dominio sin coste y sirven a Home Assistant o
  Node-RED. Si el autor prefiere paridad estricta, se quitan.

**Sobre y firma**, iguales a los de MiniKick salvo el nombre (D1):

```json
{ "schema_version": 1, "id": "<128 bits en hex>", "type": "reward", "platform": "twitch",
  "timestamp": 1764890000000, "data": { "username": "ana", "title": "Hidratarse", "message": "" } }
```

- `timestamp` son milisegundos Unix tomados de `received_at` del evento; el `id` es un número aleatorio de 128 bits
  en hexadecimal (con `rand`, sin añadir `uuid`).
- Cabeceras: `Content-Type: application/json`, `User-Agent: SYON-Webhooks/1`, `X-SYON-Event-Id`,
  `X-SYON-Timestamp` y, con secreto, `X-SYON-Signature-256` = HMAC-SHA256 de `"<timestamp>." + cuerpo`, en
  hexadecimal. Un receptor que rechace marcas de tiempo viejas se protege de repeticiones.
- **Discord**: inserción con título y color por tipo, campos, descripción de hasta 2000 caracteres,
  `allowed_mentions: {parse: []}` y sin firma. Cada valor de campo se recorta a 1024 caracteres, el límite de Discord,
  que MiniKick no aplicaba.

## 6. Los destinos y su almacén

Un destino lleva: `id` (aleatorio), `name`, `url`, `format` (`generic` o `discord`), `events`, `platforms` (por
defecto `kick` y `twitch`; `app` solo si lo pide), `secret` (vacío en Discord) y `enabled`. Un destino sin eventos o
sin plataformas se rechaza, como en MiniKick. Con una lista de eventos vacía **no se envía nada**: nada sale de la
máquina hasta que el streamer lo pide y elige qué.

**Dirección.** `http` o `https`; Discord (`discord.com`, `discordapp.com` y sus subdominios) exige `https`. Un
destino que no es Discord con `http` se acepta, porque Home Assistant y Node-RED locales son el caso típico, pero la
consola avisa. No se siguen redirecciones. El streamer es quien escribe las direcciones: ningún espectador puede
hacer que SYON pida una.

**Dónde se guardan (D2).** La dirección de Discord lleva el token en la ruta y el secreto HMAC firma las cargas: los
dos son secretos. Van en `webhooks.toml`, junto a `credentials.toml`, con el escritor atómico de
[ADR-0012](../adr/0012-almacen-de-credenciales.md), `0600` en Unix y, en Windows, la carpeta de datos restringida a
mano como ya se documentó (P21). **Quedan en claro en disco**, igual que los tokens OAuth: SYON no tiene un servicio de
cifrado (MiniKick usaba el suyo). `settings.toml` no los contiene nunca.

**Gestión.** `syon webhooks list|add|remove|enable|disable|test`. `add` lee la dirección por la entrada estándar, no
como argumento, para que no quede en el historial del intérprete de comandos; con `--generate-secret` crea un secreto
aleatorio y lo muestra una sola vez. `list` y los mensajes nunca imprimen la dirección ni el secreto, solo el nombre y
el host. `test <id|nombre>` envía un evento `test` sin pasar por la cola, imprime estado y latencia y sale con código
distinto de cero si falla. Como en recompensas, `syon run` lee los destinos al arrancar y `Engine::reload_webhooks`
los recarga en caliente desde la TUI.

## 7. Entrega

El despachador recibe cada `Event` de su cola del bus (256 eventos; si se llena, se descarta y queda contado, como
con cualquier consumidor), lo traduce y crea un trabajo por cada destino que lo acepta. El trabajador:

- **Carriles.** Un tope común de 1000 pendientes (entre la cola y los reintentos). Los efímeros se descartan al 80 %
  y los críticos al 100 %. Cada descarte se cuenta y se registra sin detalles de la carga (como mucho una línea cada
  100 efímeros; los críticos siempre).
- **Orden y concurrencia.** Una entrega en vuelo por destino y varios destinos a la vez. Así un destino lento o caído
  no retrasa a los demás, que es la diferencia con MiniKick.
- **Reintentos.** Estado 0 (error de red o plazo de 3 s para conectar y 5 s en total), 408, 429 y 5xx se reintentan;
  los demás estados (incluidos los 3xx, porque no se siguen) no, y una dirección inválida es definitiva. Cuatro
  intentos en total: la entrega y tres reintentos. La espera es `random(0, min(30 s, 2^intento))` o el `Retry-After`
  con tope de 30 s, y pausa **solo a ese destino**, cuyo siguiente trabajo espera su turno.
- **Cierre.** Al detener el engine se deja de aceptar trabajo y se espera hasta 1,5 s a lo que está en vuelo; lo
  pendiente se pierde y se anota cuántos eran.
- **Registro.** Líneas con el prefijo `webhooks:` y el nombre del destino y el tipo de evento, nunca la dirección, el
  secreto ni el cuerpo. El redactor del engine aprende de los destinos cargados (la dirección y el secreto como texto
  literal) y añade un patrón para las direcciones de Discord; cómo se engancha a `redact.rs` se concreta al
  implementarlo, con una prueba primero.

Los números (1000, 80 %, 4 intentos, 30 s, 3 s y 5 s, 1,5 s) son los de MiniKick. Son constantes, no ajustes: no hay
sección `[webhooks]` en `settings.toml`, porque el interruptor de cada destino basta (YAGNI), y se abre una si el
contraste en vivo enseña que hace falta.

El contraste del 2026-12-06 con un receptor propio no pide cambiarlas: con dos fallos seguidos (`--fail 2`) el evento llegó
al tercer intento, con el mismo id, tras esperas de unos 0,6 s y 2,3 s, dentro de lo previsto (aleatoria entre cero y
`min(30 s, 2^fallos)`). En vivo no se ejercitaron el descarte tras 4 intentos ni el límite de 1000 pendientes, que cubren
las pruebas del engine; el descarte se mira en P68. Siguen siendo las de MiniKick y sin sección `[webhooks]`.

## 8. Enfoques y dependencias

| Pieza | Elegido | Alternativa | Motivo |
|-------|---------|-------------|--------|
| Cliente HTTP | `reqwest` 0.12, ya en el árbol | `hyper` directo, `ureq` | Cero dependencias nuevas de red |
| HMAC | `hmac` 0.12 sobre `sha2` 0.10 | Escribir HMAC a mano con `sha2` | Una primitiva criptográfica no se escribe a mano; trae `digest` y `crypto-common`, que `sha2` ya usa |
| Identificador del evento | 16 bytes de `rand`, en hexadecimal | `uuid` | Sin dependencia nueva |
| Almacén | TOML `0600` | SQLite, `settings.toml` | Pocos destinos, que se editan a mano; los secretos no van en `settings.toml` |
| Concurrencia | Un planificador y entregas por destino con `tokio` | Un hilo como MiniKick | Aísla a los destinos lentos |

Dependencia nueva: **`hmac`**, con su ADR y su fila en `docs/deps.md`. Si el autor prefiere no sumarla, la
alternativa es firmar con `sha2` a mano (menos código externo, más riesgo de error).

## 9. Plan de parches (tras la aceptación)

1. Aceptación: diseño en `Aceptado`, su fila del índice, el ADR de la dependencia `hmac` y de la forma de entrega, y
   `docs/estado.md`.
2. `syon-app`: modelo, tipos de evento, `DeliveryResponse` con su regla de reintento y los dos puertos. Pruebas del
   modelo y de la regla.
3. `syon-webhook-reqwest`: formato genérico y de Discord, firma con un vector de prueba, validación de la dirección
   y transporte. Pruebas con un servidor local en un puerto efímero (cabeceras, firma, 2xx, 429 con `Retry-After`,
   5xx, 4xx, plazo y sin seguir redirecciones). `Cargo.lock` regenerado con `cargo check --workspace --offline`.
4. `syon-storage-credentials`: `webhooks.toml` con permisos y escritura atómica, y su prueba de que un archivo
   ilegible es un error que nombra el destino y no copia el contenido, y que no se sobrescribe, igual que
   `credentials.toml` ([ADR-0012](../adr/0012-almacen-de-credenciales.md)); el engine decide qué hacer con ese error.
5. `syon-engine`: traducción de eventos, despachador, trabajador (carriles, reintentos con reloj inyectado, pausa por
   destino, concurrencia, cierre), `reload_webhooks`, arranque en `Engine::start` y redactor. Prueba de integración en
   su propio binario con un servidor local.
6. `syon`: `syon webhooks …`, `/webhooks` en la TUI si se acepta D7, README de los crates, lista de `AGENTS.md`,
   `docs/deps.md`, paridad y `xtask/src/arch_check.rs` si hiciera falta (el prefijo ya está).
7. Cierre: walkthrough, `docs/estado.md`, el diseño a `Implementado` y la paridad.

## 10. Criterio de salida

- Las pruebas de los parches 2 a 6 pasan, con las comprobaciones de `AGENTS.md`, `cargo deny` y `cargo machete`.
- Un destino con una lista de eventos vacía no recibe nada, y con un evento elegido recibe solo ese.
- Ni la dirección ni el secreto aparecen en `syon.log` en ninguna prueba, también con errores de red.
- Un `500` seguido de un `200` entrega una vez tras reintentar; un `404` no se reintenta; un `429` con `Retry-After`
  pausa solo a ese destino; con la cola al 80 % se descartan `chat` y `followers` pero no `reward`.
- **En vivo, del autor:** un `test` llega a un canal real de Discord y a un receptor local con la firma comprobada, y
  un canje o un mensaje del chat reales llegan a ambos. Se anota como pendiente nuevo, sin cerrar el diseño por él.

## 11. Riesgos y pendientes

- **El chat sale de la máquina.** El tipo `chat` envía nombres y mensajes de terceros a un servicio externo; por eso
  nada se envía sin que el streamer elija el tipo, y la documentación del subcomando lo dice.
- **Secretos en claro en disco**, como los tokens OAuth, con la salvedad de Windows (P21). Un cifrado de verdad
  queda para cuando haya un almacén de secretos del sistema.
- **Eventos perdidos** al cerrar o reiniciar: no hay cola en disco. Si el uso real lo pide, se abre un diseño con un
  puerto de cola.
- **Límites de Discord** (unas 30 peticiones por minuto por webhook): un destino de Discord con `chat` se saturará en
  un directo movido y descartará lo efímero, que es lo previsto; el autor lo verá en el registro.
- **Cabeceras distintas a las de MiniKick** (D1): quien migre un receptor tiene que cambiar el nombre de las tres.

## 12. Decisiones del autor (aceptadas el 2026-12-05)

| Id | Pregunta | Recomendación |
|----|----------|---------------|
| D1 | ¿Cabeceras `X-SYON-*` (y `User-Agent: SYON-Webhooks/1`) o conservar `X-MiniKick-*`? | `X-SYON-*`: el proyecto es nuevo y no hay receptores de SYON que romper |
| D2 | ¿Dónde se guardan las direcciones y los secretos? | `webhooks.toml` junto a `credentials.toml`, en claro con `0600`; no en `settings.toml` |
| D3 | ¿Los tipos de la sección 5: una `subscription` con `months`, `followers` en lugar de `goal`, `stream_started` y `stream_ended` de más, y sin `resub`, `cheer`, `raid`, `goal` ni `command`? | Sí, los de la tabla |
| D4 | ¿Una entrega en vuelo por destino y varios destinos a la vez, en lugar del trabajador único de MiniKick? | Sí |
| D5 | ¿Sumar `hmac` o firmar a mano con `sha2`? | `hmac`, con su ADR |
| D6 | ¿Constantes de MiniKick y sin sección `[webhooks]` en los ajustes? | Sí, y se revisa tras el contraste en vivo |
| D7 | ¿Comandos `/webhooks` en la TUI para listar, probar, activar y desactivar? `add` y `remove` quedan solo en la CLI para que la dirección no pase por el feed ni por el historial de la TUI | Sí |
