# Diseño 009: servidor de overlays (F6)

- Estado: Propuesta
- Fase: F6
- Fecha: 2026-11-30
- Origen: fase F6 del [roadmap](../roadmap.md); el autor pidió el 2026-11-30 que SYON **no** tenga alertas de
  seguimiento ni las demás alertas de eventos, y que los otros overlays sí

## 1. Objetivo y alcance

Paridad con las filas «Overlays de alertas, música y chat» y «Widgets: temporizador y cronómetro, explosión de
emotes por plataforma, todos ocultables» de la [paridad](../requirements/paridad.md), **sin las alertas de
eventos**. Un servidor local que OBS abre como fuente de navegador y que muestra, en vivo, lo que ocurre en el
engine.

**Dentro:**

- El servidor local (HTTP y un WebSocket por tema), su autenticación y la entrega de medios.
- El overlay de **recompensas**: es el destino del puerto `AlertOverlay` del [diseño 008](008-recompensas.md).
- El overlay de **chat** unificado, con filtro por plataforma.
- El overlay de **música**: la página y su contrato. Quien lo alimenta es F7.
- Tres widgets: **temporizador**, **cronómetro** y **explosión de emotes**, los tres ocultables.
- Los ajustes `[overlay]`, el engine que publica y los comandos `syon overlay` para obtener las URL.

**Fuera:**

- Alertas de seguidores, suscripciones, regalos y raids, y su editor: no entran en SYON. Con ellas se van
  `alerts.html`, el ejemplo de alerta personalizada y el servicio de alertas de MiniKick. Los canjes de
  recompensas **no** se cuentan aquí: son medios asociados a una recompensa (diseño 008) y se quedan (D1).
- Los otros ocho widgets de MiniKick: shoutout, combo de emotes, encuestas, contador de muertes, marcador, mensaje
  fijado, top de chatters y reloj. La paridad solo pide los tres de arriba (D2).
- La interfaz de configuración (F9) y la fuente de la música (F7).

## 2. Qué hace MiniKick

Leído en su código (`e4d7502`, 2026-11-25), para saber qué se pide de paridad y qué no conviene copiar:

| Pieza | Archivo de MiniKick | Comportamiento |
|-------|---------------------|----------------|
| Servidor | `backend/services/overlay/overlay_manager.py` y `overlay_routes.py` | `ThreadingHTTPServer` en `127.0.0.1:8090`. Token de sesión de 32 caracteres hexadecimales, comparado en tiempo constante y guardado en los ajustes. Las páginas abren `/ws?topic=<tema>&token=…` (temas `rewards`, `chat`, `music`, `widgets` y `alerts`; el WebSocket está escrito a mano) |
| Estado al conectar | `overlay_manager.py` | Guarda lo último de música, widgets, reloj y configuración del chat, y lo reenvía al conectarse una página nueva; corrige el tiempo transcurrido del temporizador y del cronómetro |
| Medios | `overlay_routes.py` | `/media?path=<ruta del disco>&token=…`, solo para archivos que el servidor registró antes; admite `Range` para el vídeo |
| Páginas | `assets/overlays/` | `rewards.html` (390 líneas), `chat.html` con `chat.js`, `badges.js` y tres temas CSS, `music.html` (631), once widgets (`timer.html` 341, `stopwatch.html` 283, `emote_explosion.html` 282…) y `alerts.html` (977) |
| Widgets | `backend/controllers/widgets_controller.py` | Explosión: mínimo de emotes (1), partículas (15), activable por plataforma y no más de una cada 0,2 s. Temporizador `timer <duración>\|pause\|resume\|stop` y cronómetro `stopwatch start\|pause\|reset`. Cada widget se oculta con `widget_toggle` |
| Pruebas | `resources/tests/test_overlay_*` | Tamaño de trama del WebSocket, tema desconocido, medios, reconexión, reenvío del estado y que los datos del chat no se interpolen dentro de `innerHTML` |

Lo que **no** se copia tal cual:

- **`Access-Control-Allow-Origin: *`** en los medios y en el flujo SSE. Con esa cabecera cualquier página abierta
  en el navegador del streamer puede leer la respuesta si llega a conocer el token. SYON no manda cabeceras CORS.
- **La ruta del disco en la URL de los medios.** SYON sirve cada medio por un identificador opaco (sección 5): el
  servidor nunca recibe una ruta, así que no hay ruta que desviar.
- **Sin comprobar la cabecera `Host`.** En lo leído, el servidor acepta cualquier `Host`; un nombre de dominio que
  apunte a `127.0.0.1` (rebinding de DNS) llegaría hasta él. SYON rechaza los `Host` que no sean `127.0.0.1` o
  `localhost` con su puerto.
- **Leer las páginas del disco en cada petición.** SYON las incrusta en el binario (`include_str!`), como las
  credenciales de la aplicación ([ADR-0018](../adr/0018-credenciales-de-aplicacion-incrustadas.md)); no hay una
  carpeta de recursos que localizar al instalar (F10).

## 3. Punto de partida en SYON

- `AlertOverlay` y `OverlayError` ya existen en `syon-app` y `RewardService` ya es un consumidor del bus, con un
  `LogOverlay` provisional que solo escribe en el registro (F5, [WT-0.5.0_07](../walkthroughs/WT-0.5.0_07.md)).
- **`ChatMessage` no lleva emotes, color del nombre, insignias ni avatar:** solo `text`, `author`, `roles` e ids.
  Para el overlay de chat y para la explosión hacen falta los emotes. En Kick van dentro del texto como
  `[emote:<id>:<nombre>]` y en Twitch llegan en `message.fragments` de EventSub, que el traductor de SYON hoy no
  lee. Cambiar `ChatMessage` toca el dominio (F1) y los dos traductores, ya contrastados en vivo (D5).
- Los comandos de F3 (`ChatCommand`) responden con texto y **no actúan sobre el engine**; además ignoran los
  mensajes propios (`is_self == Some(true)`) para no responderse a sí mismos. El temporizador y el cronómetro
  necesitan una acción, y el propio streamer es quien más los usa (sección 7).
- No hay servidor HTTP en producción. Sí hay dos receptores mínimos de callback de OAuth escritos a mano sobre
  `tokio::net::TcpListener` (`callback.rs` de Kick y de Twitch), y `tokio-tungstenite` ya está en el árbol
  ([ADR-0015](../adr/0015-conexion-al-feed-de-kick.md)). `tungstenite` expone `derive_accept_key` y
  `tokio-tungstenite` `WebSocketStream::from_raw_socket`, que bastan para hacer el handshake a mano.
- El engine es dueño del runtime y los adaptadores reciben un `Handle` ([ADR-0011](../adr/0011-runtime-asincrono-del-engine.md)).
  `cargo xtask arch-check` rechaza un crate cuyo prefijo no conoce (`ADAPTER_PREFIXES`): hace falta `syon-overlay-`.

## 4. Arquitectura

```mermaid
flowchart LR
    plat["Plataformas (bus de eventos)"]:::ext --> feed["Consumidores del engine: chat, widgets y recompensas"]:::eng
    feed -->|"OverlayEvent"| puerto["Puerto OverlayPublisher (syon-app)"]:::app
    puerto --> srv["syon-overlay-http: HTTP y WebSocket en 127.0.0.1"]:::adp
    srv -->|"una conexión por página"| obs["Fuentes de navegador de OBS"]:::ext
    music["F7: música"]:::todo -.-> puerto

    classDef app fill:#bee3f8,stroke:#2b6cb0,color:#1a202c
    classDef adp fill:#c6f6d5,stroke:#2f855a,color:#1a202c
    classDef eng fill:#feebc8,stroke:#c05621,color:#1a202c
    classDef ext fill:#fed7d7,stroke:#c53030,color:#1a202c
    classDef todo fill:#f7fafc,stroke:#718096,color:#1a202c,stroke-dasharray:5 5
```

**`syon-app` (sin I/O ni dependencias externas).** Los datos son tipos propios y quien los serializa a JSON es el
adaptador (la regla 2 de `arch-check` impide que `syon-app` use `serde`):

```rust
/// Lo que el engine manda a las pantallas. El adaptador decide cómo viaja.
pub enum OverlayEvent {
    Chat(OverlayChatLine),                  // plataforma, autor, roles, texto y emotes ya resueltos
    Reward(RewardAlert),                    // el tipo del diseño 008
    Music(Option<NowPlaying>),              // contrato de F6; lo emite F7
    Timer(ClockState),                      // estado completo, no un delta
    Stopwatch(ClockState),
    EmoteBurst { emotes: Vec<ChatEmote>, particles: u32 },
    WidgetVisible { widget: Widget, visible: bool },
}

pub trait OverlayPublisher: Send + Sync {
    /// No espera: devuelve cuántas pantallas lo recibieron. Cero no es un error.
    fn publish(&self, event: OverlayEvent) -> Result<usize, OverlayError>;
}
```

`AlertOverlay` (F5) no cambia: el engine lo implementa como una envoltura sobre `OverlayPublisher` que manda un
`OverlayEvent::Reward` y, si nadie lo recibió, deja un `log::warn!` (hoy `LogOverlay` diría «enviada» aunque OBS
esté cerrado). `Countdown` y `Stopwatch`, las máquinas de estado del temporizador y el cronómetro, también son
tipos puros con un reloj inyectado, para probarlos sin esperar. `ClockState` lleva el estado y los instantes
**absolutos** de inicio o fin en milisegundos desde la época Unix, de modo que la página calcula el tiempo con su
reloj y el servidor no tiene que corregir nada al reenviar (MiniKick sí corrige). Se da por hecho que OBS corre
en la misma máquina que SYON.

**`syon-overlay-http` (adaptador nuevo).** Implementa `OverlayPublisher`. Un `Handle` de `tokio` y un puerto,
sin conocer al engine ni a otros adaptadores.

**`syon-engine`.** Tres consumidores del bus, cada uno con su cola acotada como los de F3 y F5: `overlay-chat`
(`Chat` → `OverlayEvent::Chat`), `widgets` (comandos del temporizador y del cronómetro, y la explosión) y
`rewards` (ya existe). Un overlay lento solo pierde sus propios eventos, queda contado y registrado, y no frena
a las plataformas ni a los demás consumidores (regla «El bus nunca bloquea»).

## 5. El servidor

**Dónde escucha.** Solo `127.0.0.1`, nunca `0.0.0.0`. Si el puerto está ocupado (por ejemplo, MiniKick abierto, que
usa el mismo `8090` por defecto), `Engine::start` lo avisa y sigue sin overlays, como hace Kick sin las
credenciales de la aplicación (P25).

| Ruta | Qué entrega |
|------|-------------|
| `GET /rewards`, `/chat`, `/music`, `/widgets/timer`, `/widgets/stopwatch`, `/widgets/emote-explosion` | La página, incrustada en el binario |
| `GET /ws?topic=<tema>` | Actualización a WebSocket. Temas: `rewards`, `chat`, `music` y `widgets` |
| `GET /media/<id>` | Un medio de una recompensa, con `Range` para vídeo y audio |

Cada petición lleva `?token=…`. No se mantienen las rutas antiguas de MiniKick (`/overlay`, `/shoutout`…): el
token cambia de todos modos, así que las fuentes de OBS se vuelven a pegar una vez.

**Defensas, todas con prueba:**

- Token de 128 bits aleatorios (32 caracteres hexadecimales), comparado en tiempo constante. Falta o falla →
  `403`. Se guarda en un archivo propio (D7) y **nunca** se escribe en el registro: las líneas del servidor
  muestran la ruta sin el parámetro `token`, y `redact.rs` lo cubre también como red de seguridad.
- Cabecera `Host` limitada a `127.0.0.1:<puerto>` y `localhost:<puerto>`; otra → `421`.
- Sin cabeceras CORS. Las páginas llevan `Cache-Control: no-store`, `X-Content-Type-Options: nosniff` y una
  `Content-Security-Policy` cerrada: `connect-src` y `media-src` solo `'self'`, `img-src` solo `'self'` y los
  dominios de emotes de Kick y de Twitch.
- Solo `GET` (y `HEAD`); lo demás → `405`. Cabecera de la petición de hasta 8 KiB (`431`) y 5 s para recibirla.
  Un máximo de 32 conexiones abiertas; las siguientes reciben `503`. Tramas del WebSocket de hasta 4 KiB, y las
  que mande la página se descartan (las páginas solo escuchan).
- **Medios por identificador.** Al recibir un `RewardAlert`, el servidor registra la ruta canónica del medio, le da
  un número y pone `/media/<id>` en el mensaje. Un `id` desconocido → `404`, exista o no un archivo así en el disco.
  Se sirven solo extensiones de `MediaKind` (diseño 008) con su `Content-Type`. Se recuerdan como máximo 1024
  registros, los más recientes.
- Las URL de los emotes las arma el adaptador de cada plataforma a partir de un identificador, con el dominio
  fijo de su CDN; nada que un espectador escriba se convierte en la URL de una imagen. Las páginas escriben el
  texto con `textContent` y nunca con `innerHTML` (hay una prueba que lo exige sobre todo el código de las
  páginas, como la de MiniKick).

**HTTP mínimo, escrito a mano.** Un analizador de la línea de petición y las cabeceras, respuestas con
`Connection: close` y `Range` para los medios. Es un `GET` de seis rutas; el precedente son los receptores de
callback de OAuth y no suma dependencias. Su coste es una superficie de ataque propia, que se acota con los
límites de arriba y con pruebas contra un cliente TCP real (D4).

**Un WebSocket por página.** El handshake se hace con `derive_accept_key` y la conexión pasa a
`WebSocketStream::from_raw_socket`, sin escribir tramas a mano. Al conectar, el servidor envía el último estado de
cada tema que se reenvía (música, temporizador, cronómetro y visibilidad de cada widget) y después los eventos
nuevos. Cada conexión tiene una cola acotada de 256 mensajes: si se llena, se descarta lo más antiguo y se cuenta.
Un `ping` cada 15 s mantiene viva la conexión y descarta las rotas.

## 6. Las páginas

Cada una es un HTML con su JavaScript y su CSS en el mismo archivo, sin herramientas de compilación ni
dependencias de JavaScript, adaptada de la de MiniKick (mismo autor) con el cliente WebSocket nuevo.

| Página | Tema | Recibe | Detalle |
|--------|------|--------|---------|
| `rewards` | `rewards` | `Reward` | Cola de 50 alertas, una a la vez; imagen con duración (5 s por defecto), vídeo y audio hasta que terminan, y un vigilante que corta lo atascado. Posición en píxeles o aleatoria. Es de la página, no del servidor (diseño 008, sección 5) |
| `chat` | `chat` | `Chat` | Líneas con la marca de la plataforma, el nombre, el texto y los emotes como imagen. Se conservan las últimas 100. Filtro `platforms=kick,twitch`, oculta los comandos por defecto |
| `music` | `music` | `Music` | Título, artista, miniatura y barra de progreso calculada con el reloj de la página. F6 entrega la página y el contrato; F7 la alimenta (D8) |
| `widgets/timer` y `widgets/stopwatch` | `widgets` | `Timer`, `Stopwatch` | Muestran el estado y calculan la cuenta con el reloj de la página |
| `widgets/emote-explosion` | `widgets` | `EmoteBurst` | Partículas con los emotes; el número y el filtro por plataforma los decide el engine |

**Apariencia.** Por parámetros de la URL (`?theme=dark|light|minimal&size=…`) y por `[overlay]`; no hay empuje de
configuración en vivo hasta que exista la interfaz (F9), que lo añadiría con un `OverlayEvent` más (D6).
**Insignias:** solo los roles de `ChatRoles` (emisor, moderador, VIP, suscriptor) como etiquetas de texto; las
imágenes de insignias de cada plataforma quedan fuera de F6.

## 7. Engine: los widgets

`WidgetService` es un consumidor del bus (`widgets`), en `syon-engine/src/widgets.rs`:

1. **Temporizador y cronómetro.** `!timer 5m`, `!timer pause|resume|stop`, `!cronometro start|pause|reset`; los
   nombres se configuran y las duraciones admiten `90`, `5m`, `1h30m`. Cada cambio publica el estado completo
   (`ClockState`).
2. **Quién puede.** Por defecto, moderadores y el propio streamer (`MinimumChatRole::Moderator`, D9). A diferencia
   de los comandos de F3, **acepta los mensajes propios** (`is_self == Some(true)` cuenta como emisor): estos
   comandos no responden en el chat, así que no hay bucle que evitar, y lo normal es que el streamer los escriba.
   Respeta los usuarios ignorados y las frases bloqueadas de `[chat]`, y no gasta el enfriamiento de los comandos
   de F3.
3. **Explosión de emotes.** Con cada mensaje que traiga emotes de imagen: al menos `min_emotes` (1), de una
   plataforma activada, y no más de una cada 200 ms. Publica un `EmoteBurst` con `particles` (15).
4. **Ocultar.** `[overlay.widgets]` activa o desactiva cada uno y se publica como `WidgetVisible`. Ocultar no
   detiene el reloj: el estado sigue corriendo y reaparece correcto.

Si D5 se rechaza, el chat sale solo con texto plano y la explosión se aplaza.

## 8. Ajustes y token

Sección `[overlay]` de `settings.toml`, con valores acotados al leerlos ([ADR-0008](../adr/0008-configuracion-toml.md)):

```toml
[overlay]
enabled = true        # el servidor arranca con `syon run`
port = 8090

[overlay.chat]
platforms = ["kick", "twitch"]
hide_commands = true

[overlay.widgets]
timer = true
stopwatch = true
emote_explosion = true
timer_command = "timer"
stopwatch_command = "cronometro"
minimum_role = "moderator"

[overlay.emote_explosion]
min_emotes = 1
particles = 15
platforms = ["kick", "twitch"]
```

Los nombres y valores definitivos se fijan en el parche de ajustes. El **token** vive en `~/.SYON/data/overlay-token`
([ADR-0020](../adr/0020-carpeta-personal-punto-syon.md)), con permiso `0600` en Unix. En Windows queda la misma
limitación que el almacén de credenciales (P21). Se crea al primer arranque y se regenera con
`syon overlay token --regenerate`, lo que invalida las URL pegadas en OBS (D7).

## 9. El binario `syon`

- `syon run` arranca el servidor si `[overlay] enabled` y lo dice por consola (`overlays: http://127.0.0.1:8090`),
  **sin** el token: la consola se copia en capturas.
- `syon overlay urls`: las URL completas de cada fuente de navegador, con su token. No necesita el engine en marcha.
- `syon overlay token --regenerate`.

No hay forma de controlar el temporizador desde otra consola: un segundo proceso no llega al engine hasta que
exista la interfaz (F9). En F6 se controla desde el chat.

## 10. Dependencias

Ninguna nueva en el árbol. El crate nuevo declara solo las funciones que usa de `tokio` (`net`, `io-util`, `time`,
`sync`, `rt`), `tokio-tungstenite`, `futures-util`, `serde_json` y `rand` (para el token), todas ya
registradas en `docs/deps.md` (ADR-0011, regla 4). Lo que sí exige papeles:

- **ADR-0025** (servidor de overlays: HTTP mínimo propio, WebSocket por tema, token, `Host` y medios por
  identificador), que se escribe en el parche de aceptación, como el ADR-0023 del diseño 008.
- Una fila de este crate en `docs/deps.md` (con la nota de que no añade crates externos) y `syon-overlay-` en
  `ADAPTER_PREFIXES` de `xtask`.
- Si el autor prefiere `hyper` o `axum` (D4), esa dependencia lleva su propio ADR y su fila.

## 11. Plan de parches (tras la aceptación)

1. `docs(design)`: aceptación del diseño 009 y ADR-0025.
2. `feat(xtask)`: `syon-overlay-` como prefijo de adaptador, con su prueba.
3. `feat(domain)`, `feat(kick)` y `feat(twitch)`: emotes y color en `ChatMessage` (tres parches, solo si D5 se acepta).
4. `feat(app)`: `OverlayEvent`, `OverlayPublisher`, `Countdown` y `Stopwatch`, con sus pruebas.
5. `feat(overlay)`: crate `syon-overlay-http`: analizador HTTP con sus límites, token y `Host`, medios por
   identificador con `Range`, WebSocket por tema con reenvío del estado y colas acotadas, probados con un cliente TCP real.
6. `feat(overlay)`: las páginas `rewards` y `chat`, con la prueba de que ningún dato de un evento llega a `innerHTML`.
7. `feat(overlay)`: las páginas de música y de los tres widgets.
8. `feat(app)` y `feat(storage)`: ajustes `[overlay]`; `feat(engine)`: `overlay-chat`, `WidgetService`, la envoltura de
   `AlertOverlay`, y el arranque y apagado del servidor en `Engine::start`.
9. `feat(syon)`: `syon overlay urls` y `token`, y la línea de arranque de `run`.
10. `docs`: walkthrough de cierre, `docs/deps.md`, paridad y estado.

## 12. Criterio de salida

- Pruebas del servidor con un cliente TCP real: token ausente o malo (`403`), `Host` ajeno (`421`), método distinto
  de `GET` (`405`), cabecera demasiado larga (`431`), tema desconocido, `Range` válido y no válido, un medio solo si
  está registrado (un archivo existente sin registrar → `404`), reenvío del estado al conectar, y un cliente lento
  que pierde sus eventos sin frenar la publicación ni a los demás clientes.
- Pruebas de las máquinas de estado con un reloj falso (inicio, pausa, reanudación, fin) y del `WidgetService`
  (rol, mensaje propio, usuarios ignorados, mínimo de emotes, plataforma y límite de 200 ms).
- Un canje con asociación genera un `OverlayEvent::Reward` con la URL `/media/<id>`; con cero pantallas conectadas
  deja una advertencia.
- Contraste en vivo (autor, con OBS): cada página como fuente de navegador; una recompensa de imagen, de vídeo y de
  audio, con su volumen; el chat de Kick y de Twitch con emotes; `!timer 5m` y `!cronometro start`; la explosión;
  ocultar un widget y refrescar la fuente, que debe reaparecer con el estado correcto; y las seis fuentes abiertas a
  la vez mientras suena un vídeo de recompensa, sin bloqueos.

## 13. Riesgos y pendientes

- **Conexiones por servidor.** Chromium limita a seis las conexiones HTTP/1.1 por origen, y los flujos SSE ocupan
  una cada uno; OBS puede compartir ese límite entre sus fuentes de navegador. Por eso el diseño usa WebSocket, que
  no cuenta en él, y lo contrasta en vivo (último punto de la sección 12). **Por confirmar en OBS**, no se verificó.
- **El audio.** Cómo suena el audio de una página dentro de OBS (control del audio por la fuente) y si el navegador
  de OBS reproduce sin gesto previo se comprueba en vivo; MiniKick ya lo resuelve, pero no se ejecutó aquí.
- **Los emotes.** Las URL de los CDN de Kick (`files.kick.com/emotes/<id>/fullsize`) y de Twitch
  (`static-cdn.jtvnw.net/emoticons/v2/<id>/default/dark/…`) salen del código de MiniKick, **no de la documentación
  oficial**; se confirman antes del parche 3. Que el texto de Kick conserve las marcas `[emote:…]` tal cual también
  falta verlo.
- **Cualquier proceso local con el token** puede conectarse. No hay forma de evitarlo con una URL pegada en OBS;
  el token no se registra y se regenera con un comando.
- **Sin entrega si no hay pantalla.** Un canje con OBS cerrado se pierde, como en MiniKick; solo queda la advertencia.
- **Las páginas son JavaScript sin pruebas de ejecución** (no hay navegador en la CI). Se prueba su contrato (qué
  evento reciben y que no usan `innerHTML`) y el resto lo cubre el contraste en vivo.
- **Numeración.** La sección 7 y D3 del diseño 008 nombran «diseño 009» para la gestión remota de recompensas. Este
  diseño toma ese número por ser el siguiente libre; la gestión remota tomará el siguiente. El 008 no se tocó (su
  frente es de otro).

## 14. Decisiones para el autor

| Id | Decisión | Propuesta |
|----|----------|-----------|
| D1 | Alcance de las alertas | Fuera las de seguidores, suscripciones, regalos y raids; **se mantiene** el overlay de recompensas (canjes con medio, diseño 008). Hay que confirmar que «demás alertas» no lo incluía |
| D2 | Widgets | Solo temporizador, cronómetro y explosión (paridad). Los otros ocho quedan fuera; combo de emotes y reloj serían baratos de añadir, y las encuestas dependen de P24 |
| D3 | Transporte | WebSocket por tema, por el límite de conexiones de Chromium. La alternativa, SSE, es más simple pero arriesga ese límite |
| D4 | Servidor HTTP | Mínimo y propio, sin dependencias. Alternativas: `hyper` (ya en el árbol por `reqwest`, pero como dependencia directa) o `axum`, cada una con ADR |
| D5 | Emotes y color en `ChatMessage` | Sí: campos nuevos en el dominio y lectura en los dos traductores. Si no, el chat sale en texto plano y la explosión se aplaza |
| D6 | Apariencia e insignias | Parámetros de URL y `[overlay]`; insignias solo de texto con `ChatRoles`; sin empuje en vivo hasta F9 |
| D7 | Token | Archivo `overlay-token` en `~/.SYON/data`, `0600`, regenerable. Alternativa: dentro de `settings.toml` |
| D8 | Música | F6 entrega la página y el contrato; F7 la alimenta |
| D9 | Control del temporizador y del cronómetro | Moderadores y el propio streamer, por comandos de chat configurables |
