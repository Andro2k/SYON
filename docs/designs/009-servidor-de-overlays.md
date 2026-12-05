# Diseño 009: servidor de overlays (F6)

- Estado: Implementado
- Fase: F6
- Fecha: 2026-11-30
- Origen: fase F6 del [roadmap](../roadmap.md); el autor pidió el 2026-11-30 que SYON **no** tenga alertas de
  seguimiento ni las demás alertas de eventos, que mantenga los canjes de recompensas y que los once widgets tengan
  paridad funcional con MiniKick. Las decisiones D1–D10 están recogidas en la sección 14; el autor aprobó el
  documento el 2026-11-30.

## 1. Objetivo y alcance

Paridad con las filas «Overlays de recompensas, música y chat» y «Widgets» de la
[paridad](../requirements/paridad.md), **sin alertas de eventos**. Un servidor local que OBS abre como fuente de
navegador y que muestra, en vivo, lo que ocurre en el engine. Los once widgets tienen el comportamiento de
MiniKick, sin copiar su código.

**Dentro:**

- El servidor local con Axum (HTTP y un WebSocket por tema), su autenticación y la entrega de medios.
- El overlay de **recompensas**: es el destino del puerto `AlertOverlay` del [diseño 008](008-recompensas.md).
- El overlay de **chat** unificado, con filtro por plataforma.
- El overlay de **música**: la página y su contrato. Quien lo alimenta es F7.
- Los once widgets, todos ocultables: shoutout, combo de emotes, encuestas, contador de muertes, marcador, mensaje
  fijado, top de chatters, reloj, temporizador, cronómetro y explosión de emotes.
- Los ajustes `[overlay]`, el engine que publica y los comandos `syon overlay` para obtener las URL.
- El estado persistente de contadores y chatters diarios, mediante el adaptador SQLite compartido con F5 y una base
  propia `widgets.sqlite3` (D10). Su implementación depende de que P33 elija la biblioteca y P28 cree el adaptador.

**Fuera:**

- Alertas de seguidores, suscripciones, regalos y raids, y su editor: no entran en SYON. Con ellas se van
  `alerts.html`, el ejemplo de alerta personalizada y el servicio de alertas de MiniKick. Los canjes de
  recompensas **no** se cuentan aquí: son medios asociados a una recompensa (diseño 008) y se quedan (D1).
- La interfaz de configuración (F9) y la fuente de la música (F7).

## 2. Qué hace MiniKick

Leído en su código (`e4d7502`, 2026-11-25), para saber qué se pide de paridad y qué no conviene copiar:

| Pieza | Archivo de MiniKick | Comportamiento |
|-------|---------------------|----------------|
| Servidor | `backend/services/overlay/overlay_manager.py` y `overlay_routes.py` | `ThreadingHTTPServer` en `127.0.0.1:8090`. Token de sesión de 32 caracteres hexadecimales, comparado en tiempo constante y guardado en los ajustes. Las páginas abren `/ws?topic=<tema>&token=…` (temas `rewards`, `chat`, `music`, `widgets` y `alerts`; el WebSocket está escrito a mano) |
| Estado al conectar | `overlay_manager.py` | Guarda lo último de música, widgets, reloj y configuración del chat, y lo reenvía al conectarse una página nueva; corrige el tiempo transcurrido del temporizador y del cronómetro |
| Medios | `overlay_routes.py` | `/media?path=<ruta del disco>&token=…`, solo para archivos que el servidor registró antes; admite `Range` para el vídeo |
| Páginas | `assets/overlays/` | `rewards.html` (390 líneas), `chat.html` con `chat.js`, `badges.js` y tres temas CSS, `music.html` (631), once widgets (`timer.html` 341, `stopwatch.html` 283, `emote_explosion.html` 282…) y `alerts.html` (977) |
| Widgets | `backend/controllers/widgets_controller.py`, `backend/workers/kick_chat_worker.py` | Shoutout de canal con avatar y enlace; combo por repeticiones del mismo emote; encuesta en vivo con opciones, votos, porcentajes y resultados; contador de muertes con sumar/restar/establecer/reiniciar/consultar; marcador de victorias y derrotas; mensaje fijado; top diario de chatters con exclusiones y reinicio; reloj local; temporizador; cronómetro; explosión de emotes. Los comandos pueden responder en chat; temporizador y cronómetro admiten control. Cada widget puede ocultarse |
| Encuestas y mensajes fijados | `backend/workers/kick_chat_worker.py`, `backend/connections/kick_connection.py` | La encuesta activa se sincroniza al conectar y durante su vida; se actualizan votos y tiempo restante, y se oculta al terminar. Los eventos de mensajes fijados se muestran y se retiran al recibir el evento de borrado. MiniKick obtiene ambos de Kick; SYON debe traducir los eventos disponibles sin asumir equivalencia en Twitch |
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
- No hay servidor HTTP en producción. Los callbacks OAuth escritos a mano no justifican mantener otro parser HTTP;
  Axum servirá páginas, medios y WebSocket con el runtime que ya posee el engine (D4).
- El engine es dueño del runtime y los adaptadores reciben un `Handle` ([ADR-0011](../adr/0011-runtime-asincrono-del-engine.md)).
  `cargo xtask arch-check` rechaza un crate cuyo prefijo no conoce (`ADAPTER_PREFIXES`): hace falta `syon-overlay-`.

## 4. Arquitectura

```mermaid
flowchart LR
    plat["Plataformas (bus de eventos)"]:::ext --> feed["Consumidores del engine: chat, widgets y recompensas"]:::eng
    feed -->|"OverlayEvent"| puerto["Puerto OverlayPublisher (syon-app)"]:::app
    puerto --> srv["syon-overlay-http: Axum sobre Hyper en 127.0.0.1"]:::adp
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
    Widget(WidgetEvent),                    // estados completos para los once widgets
}

pub enum WidgetEvent {
    Shoutout(Shoutout),
    EmoteCombo(EmoteCombo),
    Poll(Option<PollState>),
    DeathCounter(DeathCounter),
    Score(Score),
    Pinned(Option<PinnedMessage>),
    Chatters(TopChatters),
    Timer(ClockState),
    Stopwatch(ClockState),
    EmoteBurst(EmoteBurst),
    Visibility { widget: Widget, visible: bool },
}

pub trait OverlayPublisher: Send + Sync {
    /// No espera: devuelve cuántas pantallas lo recibieron. Cero no es un error.
    fn publish(&self, event: OverlayEvent) -> Result<usize, OverlayError>;
}
```

`AlertOverlay` (F5) no cambia: el engine lo implementa como una envoltura sobre `OverlayPublisher` que manda un
`OverlayEvent::Reward` y, si nadie lo recibió, deja un `log::warn!` (hoy `LogOverlay` diría «enviada» aunque OBS
esté cerrado). Los contadores, la encuesta activa, el mensaje fijado y el top diario se representan con tipos
propios; sus cambios se persisten mediante un puerto `WidgetStateStore` en `syon-app`. `Countdown` y `Stopwatch`,
las máquinas de estado del temporizador y el cronómetro, también son tipos puros con un reloj inyectado, para
probarlos sin esperar. `ClockState` lleva el estado y los instantes **absolutos** de inicio o fin en milisegundos
desde la época Unix, de modo que la página calcula el tiempo con su reloj y el servidor no tiene que corregir nada
al reenviar (MiniKick sí corrige). Se da por hecho que OBS corre en la misma máquina que SYON.

**`syon-overlay-http` (adaptador nuevo).** Implementa `OverlayPublisher` con un `Router` de Axum servido por
Hyper/Hyper-util. El adaptador configura el parser HTTP/1 para limitar la cabecera total a 8 KiB y el plazo de
lectura a 5 s; `axum::serve` no expone esos controles. Usa el servicio de conexión con soporte de upgrades para
WebSocket, convierte la E/S de Tokio para Hyper y limita a 32 las conexiones aceptadas. Recibe un `Handle` de
`tokio` y un puerto, sin conocer al engine ni a otros adaptadores. El runtime sigue perteneciendo al engine.

**`syon-engine`.** Consumidores del bus con colas acotadas como los de F3 y F5: `overlay-chat`
(`Chat` → `OverlayEvent::Chat`), `widgets` (once widgets y comandos), y `rewards` (ya existe). Un overlay lento
solo pierde sus propios eventos, queda contado y registrado, y no frena a las plataformas ni a los demás
consumidores (regla «El bus nunca bloquea»).

## 5. El servidor

**Dónde escucha.** Solo `127.0.0.1`, nunca `0.0.0.0`. Si el puerto está ocupado (por ejemplo, MiniKick abierto, que
usa el mismo `8090` por defecto), `Engine::start` lo avisa y sigue sin overlays, como hace Kick sin las
credenciales de la aplicación (P25).

| Ruta | Qué entrega |
|------|-------------|
| `GET /rewards`, `/chat`, `/music` | Cada página, incrustada en el binario |
| `GET /widgets/<slug>` | Una página por widget: `shoutout`, `emote-combo`, `poll`, `deaths`, `score`, `pinned`, `chatters`, `clock`, `timer`, `stopwatch` o `emote-explosion` |
| `GET /ws?topic=<tema>` | Actualización a WebSocket. Temas: `rewards`, `chat`, `music` y `widgets` |
| `GET /media/<id>` | Un medio de una recompensa, con `Range` para vídeo y audio |

Cada petición lleva `?token=…`. No se mantienen las rutas antiguas de MiniKick (`/overlay`, `/shoutout`…): el
token cambia de todos modos, así que las fuentes de OBS se vuelven a pegar una vez.

**Defensas, todas con prueba:**

- Token de 128 bits aleatorios (32 caracteres hexadecimales), comparado en tiempo constante. Falta o falla →
  `403`, usando `subtle` para la comparación. Se guarda en un archivo propio (D7) y **nunca** se escribe en el
  registro: las líneas del servidor muestran la ruta sin el parámetro `token`, y `redact.rs` lo cubre también como
  red de seguridad.
- Cabecera `Host` limitada a `127.0.0.1:<puerto>` y `localhost:<puerto>`; otra → `421`.
- Sin cabeceras CORS. Las páginas llevan `Cache-Control: no-store`, `X-Content-Type-Options: nosniff` y una
  `Content-Security-Policy` cerrada: `connect-src` y `media-src` solo `'self'`, `img-src` solo `'self'`, `data:` y
  los dominios de emotes de Kick y de Twitch y el de las miniaturas de YouTube (`i.ytimg.com`, F7).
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

**Axum sobre Hyper/Hyper-util.** Axum registra rutas tipadas para páginas, medios y WebSocket y aplica
autenticación, comprobación de `Host` y cabeceras de seguridad. Hyper/Hyper-util sirve ese `Router` para poder
configurar límites del parser HTTP que `axum::serve` no expone: búfer máximo de 8 KiB y plazo de lectura de
cabeceras de 5 s. Se descarta el parser manual porque introduce superficie de ataque propia. Las tres dependencias
Directas quedan registradas en ADR y `docs/deps.md` (D4).

**Un WebSocket por página.** Axum hace el handshake y las tramas; las páginas solo escuchan. Al conectar, el
servidor envía el último estado de cada tema que se reenvía (música, encuesta, mensaje fijado, contadores,
chatters, temporizador, cronómetro y visibilidad de cada widget) y después los eventos nuevos. Cada conexión
tiene una cola acotada de 256 mensajes: si se llena, se descarta lo más antiguo y se cuenta. Un `ping` cada 15 s
mantiene viva la conexión y descarta las rotas.

## 6. Las páginas

Cada una es un HTML con su JavaScript y su CSS en el mismo archivo, sin herramientas de compilación ni
dependencias de JavaScript, inspirada en los comportamientos de MiniKick pero escrita sin copiar su código.

| Página | Tema | Recibe | Detalle |
|--------|------|--------|---------|
| `rewards` | `rewards` | `Reward` | Cola de 50 alertas, una a la vez; imagen con duración (5 s por defecto), vídeo y audio hasta que terminan, y un vigilante que corta lo atascado. Posición en píxeles o aleatoria. Es de la página, no del servidor (diseño 008, sección 5) |
| `chat` | `chat` | `Chat` | Líneas con la marca de la plataforma, el nombre, el texto y los emotes como imagen. Se conservan las últimas 100. Filtro `platforms=kick,twitch`, oculta los comandos por defecto |
| `music` | `music` | `Music` | Título, artista, miniatura y barra de progreso calculada con el reloj de la página. F6 entrega la página y el contrato; F7 la alimenta (D8) |
| `widgets/shoutout` | `widgets` | `Shoutout` | Muestra nombre, avatar y enlace del canal mencionado; el comando también envía al chat la respuesta configurada |
| `widgets/emote-combo` | `widgets` | `EmoteCombo` | Muestra una repetición del mismo emote al superar el mínimo dentro del intervalo configurado; admite activación manual |
| `widgets/poll` | `widgets` | `Poll` | Pregunta, opciones, votos, porcentajes, tiempo restante y fase de resultados/ganador; se oculta al terminar o borrar la encuesta |
| `widgets/deaths` | `widgets` | `DeathCounter` | Contador persistente con suma, resta, valor explícito, reinicio y consulta por comando |
| `widgets/score` | `widgets` | `Score` | Marcador persistente de victorias y derrotas, modificable, reiniciable y consultable por comando |
| `widgets/pinned` | `widgets` | `Pinned` | Muestra el texto y autor del mensaje fijado; se oculta al recibir el evento de retirada |
| `widgets/chatters` | `widgets` | `TopChatters` | Clasificación del día por mensajes, total agregado y color/insignias disponibles; excluye bots y comandos según ajustes; comando para consultar y reiniciar |
| `widgets/clock` | `widgets` | `Visibility` | Hora local, calculada por la página; parámetros de URL para 12/24 horas y segundos |
| `widgets/timer` | `widgets` | `Timer` | Cuenta atrás cuyo estado se calcula con el reloj de la página |
| `widgets/stopwatch` | `widgets` | `Stopwatch` | Cronómetro cuyo estado se calcula con el reloj de la página |
| `widgets/emote-explosion` | `widgets` | `EmoteBurst` | Partículas con los emotes; mínimo, cantidad, plataforma y límite de frecuencia los decide el engine |

**Apariencia.** Por parámetros de la URL (`?theme=dark|light|minimal&size=…`) y por `[overlay]`; no hay empuje de
configuración en vivo hasta que exista la interfaz (F9), que lo añadiría con un `OverlayEvent` más (D6).
**Insignias:** solo los roles de `ChatRoles` (emisor, moderador, VIP, suscriptor) como etiquetas de texto; las
imágenes de insignias de cada plataforma quedan fuera de F6.

Los eventos de encuesta y mensaje fijado se implementan para las fuentes de plataforma que SYON pueda traducir;
la referencia MiniKick los obtiene de Kick. El alcance no inventa eventos equivalentes de Twitch que no existan
en su API/EventSub. Las páginas consumen snapshots al conectar, además de las actualizaciones en vivo.

## 7. Engine: los widgets

`WidgetService` es un consumidor del bus (`widgets`), en `syon-engine/src/widgets.rs`. Los comandos se configuran
por widget; por defecto requieren moderador o streamer. Aceptan mensajes propios (`is_self == Some(true)`), pues
son precisamente una vía de control del streamer (D9). Respetan usuarios ignorados y frases bloqueadas de
`[chat]`, y no consumen el enfriamiento de comandos de F3.

1. **Comandos.** `!shoutout <canal>` muestra avatar/enlace y responde en el chat; el contador de muertes suma,
   resta, fija, reinicia o consulta; el marcador actualiza victorias/derrotas, reinicia o consulta; el top de
   chatters se consulta o reinicia; `!combo [emote]` permite probar el combo. `!timer <duración|pause|resume|stop>`
   y `!cronometro <start|pause|reset>` controlan los relojes. Los nombres, permisos y enfriamientos se configuran.
2. **Encuesta y mensaje fijado.** Los eventos de Kick actualizan snapshots tipados de pregunta/opciones/votos y
   del mensaje fijado; al borrar o terminar se publica el estado vacío. No hay comando que fabrique esos eventos.
3. **Chatters diarios.** Cuenta mensajes válidos, con configuración para incluir comandos y exclusión de bots.
   Persiste por fecha, conserva siete días y publica el top configurable y el total; un comando reinicia el día.
4. **Combo y explosión de emotes.** El combo cuenta repeticiones del mismo emote dentro de un límite de tiempo y
   publica al llegar al mínimo. La explosión exige al menos `min_emotes` (1), usa `particles` (15), respeta las
   plataformas habilitadas y no se dispara más de una vez cada 200 ms.
5. **Relojes.** El reloj de pared presenta la hora local y no requiere estado persistente. Temporizador y
   cronómetro publican snapshots completos; ocultarlos no detiene la cuenta y al reconectar se recupera el estado.
6. **Estado duradero.** `WidgetStateStore` guarda marcador, muertes y chatters por día en `widgets.sqlite3`,
   mediante `syon-storage-sqlite`; no escribe esos datos en `settings.toml`. La decisión de biblioteca P33 y el
   adaptador de F5 P28 son prerrequisitos de la persistencia.
7. **Ocultar.** `[overlay.widgets]` activa/desactiva cada una de las once páginas y publica `Visibility`. Ocultar
   conserva el estado y al reactivar se presenta el snapshot vigente.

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
shoutout_enabled = true
emote_combo_enabled = true
poll_enabled = true
death_enabled = true
score_enabled = true
pinned_enabled = true
chatters_enabled = true
clock_enabled = true
timer_enabled = true
stopwatch_enabled = true
emote_explosion_enabled = true
shoutout_command = "shoutout"
combo_command = "combo"
death_command = "death"
score_command = "score"
chatters_command = "topchatters"
timer_command = "timer"
stopwatch_command = "cronometro"
minimum_role = "moderator"

[overlay.widgets.emote_combo]
min_combo = 3
timeout_seconds = 5

[overlay.emote_explosion]
min_emotes = 1
particles = 15
platforms = ["kick", "twitch"]

[overlay.widgets.chatters]
top_count = 5
include_commands = false
keep_days = 7
```

El bloque es ilustrativo; los tipos y límites definitivos se fijan en el parche de ajustes. El **token** vive en
`~/.SYON/data/overlay-token`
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

## 10. Enfoques y dependencias

Se consideraron tres formas de servir HTTP y WebSocket:

| Enfoque | Ventaja | Coste |
|---------|---------|-------|
| Parser HTTP propio sobre Tokio | Sin dependencia directa nueva y control total de las rutas | Mantener parsing, límites, errores y superficie de seguridad propios |
| Hyper directo | Control HTTP de bajo nivel y uso de la pila habitual de Rust | Más integración manual de rutas y WebSocket, sin una ventaja necesaria para estas páginas |
| Axum con `axum::serve` | Rutas y WebSocket tipados, middleware para token/`Host` y uso del runtime Tokio existente | No permite configurar el límite de cabeceras de 8 KiB ni el plazo de 5 s |
| Axum Router servido con Hyper/Hyper-util | Rutas y WebSocket tipados, runtime Tokio existente y control del parser HTTP | Cuatro dependencias directas y más integración de bajo nivel que `axum::serve` |

**Decisión del autor (D4): Axum Router sobre Hyper/Hyper-util.** Conserva las rutas y WebSocket tipados y permite
cumplir los límites HTTP aprobados. No se usará un parser manual ni se expondrá el servidor fuera de loopback.

Axum, Hyper, Hyper-util y Subtle son dependencias directas nuevas de `syon-overlay-http`; se fijarán a versiones
exactas compatibles en el parche de implementación. Tokio, `serde_json`, `rand` y `futures-util` ya existen en el
árbol.
No se usará `tokio-tungstenite` directamente en producción para el servidor: Axum provee la capa WebSocket. La
prueba de cliente puede usar dependencias de desarrollo existentes.

- **ADR-0026:** servidor de overlays con Axum, WebSocket por tema, token, comprobación de `Host` y medios por id.
- **ADR-0027:** adopción de Axum, Hyper, Hyper-util y Subtle como dependencias directas, con alternativas,
  versiones, uso de comparación en tiempo constante y límites HTTP.
- Registrar las cuatro dependencias en `docs/deps.md`, añadir `syon-overlay-` a `ADAPTER_PREFIXES` y validar con
  `cargo deny`.
- El estado de widgets reutiliza `syon-storage-sqlite` de F5 a través de un puerto propio; la biblioteca no se
  duplica. Esta integración queda condicionada a P33 y al adaptador de P28 (D10).

## 11. Plan de parches (tras la aceptación)

1. `docs(design)`: ADR-0026 y ADR-0027; registro de Axum, Hyper y Hyper-util en `docs/deps.md`.
2. `feat(xtask)`: `syon-overlay-` como prefijo de adaptador, con su prueba.
3. `feat(domain)`, `feat(kick)` y `feat(twitch)`: emotes/color en `ChatMessage` y traducción de eventos de encuesta
   y mensaje fijado que estén disponibles en cada plataforma, con pruebas por forma de evento.
4. `feat(app)`: eventos tipados para las páginas y los once widgets, `OverlayPublisher`, `WidgetStateStore`,
   `Countdown` y `Stopwatch`, con sus pruebas.
5. `feat(overlay)`: crate `syon-overlay-http` con Axum Router sobre Hyper/Hyper-util: límites de cabecera y
   conexiones, token y `Host`, páginas embebidas, medios por id con `Range`, WebSocket por tema, snapshots y colas
   acotadas; pruebas con cliente HTTP/WebSocket real.
6. `feat(overlay)`: páginas de recompensas, chat y música, con pruebas de contrato y seguridad del DOM.
7. `feat(overlay)`: las once páginas de widgets, eventos, apariencia por URL y ocultación/restauración.
8. `feat(storage)` (tras P33/P28): persistencia en `widgets.sqlite3` con el adaptador SQLite compartido.
9. `feat(app)` y `feat(storage)`: ajustes `[overlay]`; `feat(engine)`: `overlay-chat`, `WidgetService`, la envoltura
   de `AlertOverlay`, almacenamiento de widgets y arranque/apagado del servidor en `Engine::start`.
10. `feat(syon)`: `syon overlay urls` y `token`, y la línea de arranque de `run`.
11. `docs`: walkthrough de cierre, `docs/deps.md`, paridad y estado.

## 12. Criterio de salida

- Pruebas del servidor Axum con cliente HTTP/WebSocket real: token ausente o malo (`403`), `Host` ajeno (`421`),
  método distinto de `GET` (`405`), cabecera demasiado larga (`431`), tema/ruta desconocidos, `Range` válido e
  inválido, un medio solo si está registrado (archivo no registrado → `404`), snapshot al conectar y un cliente
  lento que pierde eventos sin frenar la publicación ni a otros clientes.
- Pruebas de widgets: comandos y permisos para moderador/streamer (incluido `is_self`), filtros de ignorados,
  contador y marcador persistidos, chatters diarios con exclusiones y caducidad, actualización/fin de encuesta,
  mensaje fijado/borrado, shoutout, combo, mínimo de emotes, plataforma y límite de 200 ms, y cada visibilidad.
- Pruebas de `Countdown` y `Stopwatch` con reloj falso (inicio, pausa, reanudación y fin), y de lectura/escritura
  de `WidgetStateStore` con el adaptador elegido en P33.
- Un canje con asociación genera un `OverlayEvent::Reward` con la URL `/media/<id>`; con cero pantallas conectadas
  deja una advertencia.
- Contraste en vivo (autor, con OBS): las catorce páginas como fuentes de navegador; recompensa de imagen, vídeo y
  audio con volumen; chat Kick/Twitch con emotes; comando de shoutout, combo, encuesta y mensaje fijado de Kick,
  contador, marcador, top de chatters, reloj, temporizador, cronómetro y explosión; ocultar/restaurar cada widget y
  refrescar su fuente con estado correcto; todas las páginas abiertas mientras suena vídeo, sin bloqueos.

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
- **Eventos de Kick.** Las encuestas y mensajes fijados de MiniKick vienen de eventos/feed de Kick y una consulta
  de reconciliación para la encuesta. SYON aún no modela `PollUpdateEvent` ni `PollDeleteEvent`; hay que confirmar
  los payloads con fixtures/documentación y el contraste en vivo. La paridad con Twitch no se presupone donde no
  exista una fuente equivalente.
- **Persistencia de widgets.** El estado duradero depende de la decisión de biblioteca SQLite P33 y del adaptador
  `syon-storage-sqlite` de F5 P28. Las páginas y tipos puros pueden avanzar sin ellos; no se cierra F6 hasta probar
  la lectura y escritura de `widgets.sqlite3`.
- **Servidor HTTP y autenticación.** Axum, Hyper, Hyper-util y Subtle son dependencias directas nuevas. Sus
  versiones y funciones exactas se fijan en ADR-0027; `cargo deny` y la CI de Windows/Linux deben pasar antes de
  integrar. El límite de 8 KiB depende de configurar el búfer HTTP/1 de Hyper al mínimo permitido; una prueba de
  integración verifica el rechazo de una cabecera que exceda ese tamaño.
- **Cualquier proceso local con el token** puede conectarse. No hay forma de evitarlo con una URL pegada en OBS;
  el token no se registra y se regenera con un comando.
- **Sin entrega si no hay pantalla.** Un canje con OBS cerrado se pierde, como en MiniKick; solo queda la advertencia.
- **Las páginas son JavaScript sin pruebas de ejecución** (no hay navegador en la CI). Se prueba su contrato (qué
  evento reciben y que no usan `innerHTML`) y el resto lo cubre el contraste en vivo.
- **Numeración.** La sección 7 y D3 del diseño 008 nombran «diseño 009» para la gestión remota de recompensas. Este
  diseño toma ese número por ser el siguiente libre; la gestión remota tomará el siguiente. El 008 no se tocó (su
  frente es de otro).

## 13 bis. Cómo quedó la implementación

Lo que difiere de lo escrito arriba, para quien lea el diseño antes que el código:

- **Avatar del shoutout.** El widget muestra el nombre y el enlace del canal; no hay avatar (`Shoutout.avatar` es
  `None`) porque no se llamó a la API de ninguna plataforma. Queda como P52.
- **Chatters.** Cuentan los mensajes de cualquiera que no esté en `bot_users`, también los del propio streamer. Si
  SYON responde desde su misma cuenta, esas respuestas no son comandos y cuentan como mensajes suyos: quien quiera
  evitarlo pone su cuenta en `bot_users`.
- **Almacén ilegible.** Si `widgets.sqlite3` no se puede leer al arrancar, los widgets arrancan en blanco y **no
  guardan nada** en esa sesión, para no sobrescribir lo que haya en el archivo.
- **Token.** `syon overlay token --regenerate` no imprime el token (se ve con `syon overlay urls`) y no cambia el que
  ya usa un `syon run` en marcha: hay que reiniciarlo.
- **Encuesta terminada.** Al terminar o borrarse, la página recibe el estado vacío; no hay fase de resultados.

## 14. Decisiones del autor

Las decisiones D1–D10 siguientes se confirmaron en conversación el 2026-11-30. El autor aprobó el diseño
actualizado el 2026-11-30; después confirmó Hyper/Hyper-util debajo del Router de Axum para conservar los límites
HTTP descritos en la sección 5.

| Id | Decisión | Acuerdo |
|----|----------|-----------|
| D1 | Alcance de las alertas | Confirmado: excluir alertas de seguidores, suscripciones, regalos y raids; conservar el overlay de recompensas/canjes de F5 |
| D2 | Widgets | Confirmado: incluir los once widgets con paridad funcional con MiniKick, sin copiar su código |
| D3 | Transporte | Confirmado: WebSocket por tema, para no depender de SSE y sus conexiones HTTP/1.1 |
| D4 | Servidor HTTP | Confirmado: Axum Router sobre Hyper/Hyper-util, con 8 KiB de búfer máximo y 5 s de plazo de lectura de cabeceras. Alternativas: `axum::serve` (no expone esos controles) y parser manual (más superficie propia) |
| D5 | Emotes y color en `ChatMessage` | Confirmado: añadir los datos de emotes y color al modelo del dominio y traducirlos en Kick y Twitch; las páginas dibujan texto de forma segura |
| D6 | Apariencia e insignias | Confirmado: apariencia por URL y ajustes; insignias como etiquetas de texto; sin configuración en vivo hasta F9 |
| D7 | Token | Confirmado: archivo separado `~/.SYON/data/overlay-token`, regenerable y con permisos restringidos en Unix |
| D8 | Música | Confirmado: F6 entrega la página y el contrato; F7 la alimenta |
| D9 | Control por chat | Confirmado: los comandos de widgets se controlan por moderadores y streamer; se aceptan mensajes propios del streamer |
| D10 | Persistencia de widgets | Confirmado: reutilizar el adaptador SQLite compartido con F5 y una base `widgets.sqlite3`; depende de resolver P33 y completar P28 |
