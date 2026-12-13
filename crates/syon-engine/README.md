# syon-engine

Ensamblado de SYON: conecta los puertos de [`syon-app`](../syon-app/README.md) con
implementaciones reales y corre sin interfaz. Es el único crate, junto con el binario, que
puede nombrar adaptadores concretos (ver
[ADR-0003](../../docs/adr/0003-arquitectura-hexagonal-workspace.md) y el
[diseño 001](../../docs/designs/001-nucleo-dominio-eventos.md)).

## Cómo se conecta

El engine es donde se enchufan los adaptadores a los puertos: lee los ajustes, crea el bus, recibe los eventos de las plataformas y envía las respuestas del chat.

```mermaid
flowchart LR
    file[("settings.toml")]:::ext
    store["TomlSettingsStore"]:::adp
    subgraph engine["syon-engine"]
        start["Engine::start<br/>ajustes · registro · runtime"]:::eng
        bus(["EventBus<br/>un canal acotado por consumidor"]):::eng
        auto["chat_automation<br/>comandos · filtros · antispam"]:::eng
        handle["ChatHandle<br/>registro de emisores"]:::eng
    end
    kick["KickConnector"]:::adp
    twitch["TwitchConnector"]:::adp
    ksend["KickChatSender"]:::adp
    tsend["TwitchChatSender"]:::adp
    file --> store
    store -->|"load"| start
    start -->|"crea"| bus
    kick -->|"publish del evento"| bus
    twitch -->|"publish del evento"| bus
    bus -->|"el evento, en su cola"| auto
    auto -->|"respuesta"| handle
    handle --> ksend
    handle --> tsend

    classDef dom fill:#e9d8fd,stroke:#6b46c1,color:#1a202c
    classDef app fill:#bee3f8,stroke:#2b6cb0,color:#1a202c
    classDef adp fill:#c6f6d5,stroke:#2f855a,color:#1a202c
    classDef eng fill:#feebc8,stroke:#c05621,color:#1a202c
    classDef bin fill:#e2e8f0,stroke:#4a5568,color:#1a202c
    classDef ext fill:#fed7d7,stroke:#c53030,color:#1a202c
    classDef todo fill:#f7fafc,stroke:#718096,color:#1a202c,stroke-dasharray:5 5
```

`chat_automation` solo existe si `[chat]` tiene comandos configurados. Los conectores y los emisores los registra quien arranca las plataformas (`add_connector` y `add_chat_sender`), no `Engine::start`.

Colores: morado, dominio · azul, puertos de `syon-app` · verde, adaptadores · naranja, engine · gris, binario · rojo, sistemas externos. Línea discontinua: relación que aún no existe o que solo implementa un puerto.


## Qué hace

- `EventBus`: implementa `EventSink` y reparte cada evento a todos los consumidores, cada uno con
  su propio canal acotado de `Arc<Event>` ([ADR-0007](../../docs/adr/0007-bus-de-eventos.md)).
- `SubscriberStats`: nombre, capacidad, eventos en cola y descartados de cada consumidor.
- Automatización de chat: una cola acotada y un consumidor secuencial aplican comandos configurados,
  roles, filtros, deduplicación y límites antes de responder. El eco propio se correlaciona por autor,
  id de envío y texto pendiente, sin registrar contenido de chat.
- `ChatHandle::send_async` permite enviar desde tareas del runtime; `send` conserva el uso síncrono
  desde fuera de él.
- `AppPaths`: carpetas de configuración, datos, caché y registros y las rutas de `settings.toml`, `syon.log` y
  `syon.sqlite3` ([ADR-0009](../../docs/adr/0009-rutas-de-datos.md)). Es el único lugar que consulta el
  sistema operativo.
- Recompensas ([diseño 008](../../docs/designs/008-recompensas.md)): `Engine::start` lee `syon.sqlite3` con
  [`syon-storage-sqlite`](../syon-storage-sqlite/README.md) y arranca el `RewardService`, un consumidor del
  bus que, al canjearse una recompensa con medio asociado, manda la alerta al overlay: al servidor de overlays si
  está en marcha y, si no (desactivado o con el puerto ocupado), a `LogOverlay`, que solo registra la alerta. Un archivo ausente no se crea y uno
  ilegible se avisa en el registro y se arranca sin asociaciones, sin tocarlo. `Engine::reload_rewards` vuelve
  a leer el archivo sin parar el servicio, pero hoy nadie lo llama: un cambio lo aplica el siguiente arranque
  (decisión del autor, P39; la interfaz de F9 lo llamará). `Engine::observe_rewards` fija quién se entera del
  resultado de cada canje (`RewardOutcome`: sin asociación, archivo ausente, enviada al overlay…); `syon run`
  lo usa para decirlo por la consola.
- Servidor de overlays ([diseño 009](../../docs/designs/009-servidor-de-overlays.md)): si `[overlay] enabled` es
  verdadero (lo es por defecto), `Engine::start` lee o crea el token (sección `[overlay]` de `data/credentials.toml`, 128 bits, modo `0600`
  en Unix; `load_or_create_overlay_token`), abre `127.0.0.1:<puerto>` con
  [`syon-overlay-http`](../syon-overlay-http/README.md) **antes de seguir** y arranca `overlay_chat`, un
  consumidor del bus que convierte cada mensaje de chat en una línea para las pantallas (emotes, color y roles;
  `is_command` si empieza por el prefijo de `[chat]`). Un puerto ocupado o un token ilegible se avisan en el
  registro y el engine sigue sin overlay, con las plataformas funcionando. El registro dice la dirección
  (`http://127.0.0.1:<puerto>`) pero nunca el token. Al soltar el engine se detienen el servidor y sus conexiones.
  `Engine::overlay_publisher()` entrega el publicador (lo usará F7 para la música), `overlay_addr()` la dirección y
  `overlay_connections()` las pantallas conectadas.
- Música ([diseño 011](../../docs/designs/011-musica-y-playlists.md)): si `[music] enabled` es verdadero,
  `Engine::start` crea el `MusicService` con el cliente de YouTube
  ([`syon-music-youtube`](../syon-music-youtube/README.md)), el reproductor de `rodio` y `syon.sqlite3`.
  Un único trabajador toma las pistas de la cola de una en una, las abre, las reproduce y publica en el overlay
  la pista que suena, con su pausa y quien la pidió. Con la actual sonando abre por adelantado la siguiente. Salta
  una pista que no se pudo abrir o reproducir y avisa a quien la pidió. Guarda la cola y el volumen y los
  recupera al arrancar (`persist_queue`). Un consumidor del bus atiende los comandos del chat (`sr`, `skip`,
  `song`, `pause`, `resume`, `playlist`, `volume`, con los nombres de `[music.commands]`) con las mismas reglas
  que la automatización del chat: sin mensajes propios ni de origen dudoso y con los filtros de `[chat]`.
  Saltar, pausar, reanudar y cambiar el volumen son de moderadores; quien no lo es no recibe respuesta. Cada
  petición va en su propia tarea, hasta ocho a la vez, para que la red no frene la lectura del bus.
  `Engine::music()` entrega el `MusicHandle` para pedir, saltar y pausar desde fuera del chat.
  Si la voz y la música están activadas, la música baja al 30 % de su volumen mientras la voz habla (ducking,
  D4) y recupera el suyo 600 ms después de que calle, para que no suba y baje entre dos frases seguidas; el
  volumen que eligió no cambia.

- Registro de diagnóstico ([ADR-0006](../../docs/adr/0006-registro-de-diagnostico.md)): la consola
  muestra `warn` y `syon.log` (16 MB, pasa a `syon.log.1`) el nivel de `[logging].level`, que `SYON_LOG`
  reemplaza. Conserva las últimas 5 ejecuciones, escribe una línea de marca por arranque, pasa cada línea
  por el redactor de secretos y registra los pánicos.

- `Engine`: el arranque ([ADR-0010](../../docs/adr/0010-arranque-del-engine.md)). Lee `settings.toml` con
  [`syon-storage-toml`](../syon-storage-toml/README.md), inicia el registro con el nivel de los ajustes y
  crea el bus. Un archivo de ajustes inválido se aparta como `settings.toml.invalid` y se usan los valores
  por defecto; nunca se guarda nada encima.

Todavía no hay binario que llame a `Engine::start`; el crate `syon` se crea con su fase.

## Qué no hace

- `publish` nunca espera: un consumidor lento pierde sus propios eventos, queda contado y
  registrado, y no frena a quien publica ni a los demás.
- No decide qué hace cada consumidor con un evento; eso es de los módulos que se suscriben.
- `AppPaths` no crea carpetas: las crea quien escribe el archivo.
- `Engine::start` no guarda ajustes al arrancar, ni tras un archivo inválido ni con el archivo ausente, y
  solo puede llamarse una vez por proceso (el registro es global).
- El redactor es una red de seguridad: reconoce secretos por el nombre de su clave y no detecta un valor
  suelto. La regla sigue siendo no registrar secretos.
- No contiene lógica de negocio ni conoce el formato de ninguna plataforma.
- El overlay aún no tiene el servicio de widgets (comandos, contadores, chatters, relojes y encuestas llegan en la
  siguiente entrega de F6): hoy solo lleva el chat y las alertas de recompensas.

## API pública

| Elemento | Para qué sirve |
|----------|----------------|
| `EventBus::new()` | Crea un bus; es barato de clonar y las copias comparten consumidores |
| `EventBus::subscribe(nombre, capacidad)` | Devuelve un `mpsc::Receiver<Arc<Event>>` propio; al soltarlo se retira |
| `EventBus::stats()` | `Vec<SubscriberStats>` de los consumidores activos |
| `impl EventSink for EventBus` | Punto de entrada de los productores |
| `AppPaths::from_system()` | Resuelve las carpetas con las convenciones del sistema; error `PathsError` si no hay carpeta personal |
| `AppPaths::under(raíz)` | Reparte `config`, `data`, `cache` y `logs` bajo una raíz, sin consultar el sistema (pruebas) |
| `Engine::start(paths, versión)` | Lee los ajustes, inicia el registro y crea el bus; error `StartError` si el registro falla |
| `Engine::paths()`, `settings()`, `bus()` | Accesos a lo que el engine arrancó |
| `init_logging(&AppPaths, &LoggingConfig)` | Instala el registro y el hook de pánico; una sola vez por proceso (`LoggingError::AlreadyInitialized`) |
| `LoggingConfig::from_env(&LoggingSettings, versión)` | Nivel de los ajustes y filtro de `SYON_LOG`; sus campos son públicos para quien no use el entorno |
| `config_dir`, `data_dir`, `cache_dir`, `settings_file`, `log_file`, `credentials_file`, `database_file`, `logs_dir` | Accesos a las rutas resueltas |
| `Engine::overlay_publisher()`, `overlay_addr()`, `overlay_connections()` | Publicador hacia las pantallas, dirección del servidor de overlays y pantallas conectadas; `None` o cero si no está en marcha |
| `Engine::music()` | `MusicHandle` de la música (`None` con `[music] enabled = false`): `request`, `enqueue`, `skip`, `pause`, `resume`, `volume`, `set_volume`, `now_playing`, `positions_of`, `entry_at`, `upcoming_len`, `last_outcome`, `last_failure` y, para las playlists, `playlists`, `playlist_tracks`, `create_playlist`, `add_to_playlist`, `remove_from_playlist` y `play_playlist` |
| `migrate_layout` | Migra `~/.SYON` desde la disposición anterior a ADR-0048 |
| `load_or_create_overlay_token(&AppPaths, regenerar)` | Lee o crea el token de los overlays (`OverlayTokenFileError` si falla el archivo) |
| `Engine::reload_rewards()` | Vuelve a leer las asociaciones de recompensas y las aplica sin reiniciar; hoy nadie lo llama |
| `Engine::observe_rewards(observador)` | Fija el `RewardObserver` que recibe el evento y el `RewardOutcome` de cada canje; debe volver pronto |
| `home_dir()` | Carpeta personal (`Some` solo con `from_system`); la usa el registro para ocultarla |
- Webhooks salientes ([diseño 014](../../docs/designs/014-webhooks-salientes.md),
  [ADR-0035](../../docs/adr/0035-webhooks-salientes-con-hmac-y-reqwest.md)): un consumidor del bus llamado
  `webhooks` traduce cada evento (`webhook_events`) y lo entrega a los destinos de `webhooks.toml` que lo pidieron.
  Cada destino activo tiene su tarea, con **una entrega en vuelo por destino**: un destino lento o caído no retrasa a
  los demás. Un tope común de 1000 trabajos pendientes (en cola o esperando un reintento) descarta los efímeros (chat,
  seguidores y música) al 80 % y los críticos al 100 %; cuatro intentos por entrega, con espera aleatoria de hasta
  30 s o el `Retry-After` del destino con ese mismo tope. No hay cola en disco: al soltar el engine se espera hasta
  1,5 s a lo que está en vuelo y lo pendiente se pierde, anotando cuántos eran. `Engine::reload_webhooks` aplica un
  `webhooks.toml` nuevo sin parar el servicio (un destino igual conserva su cola) y `Engine::webhook_stats` cuenta
  pendientes, entregados, perdidos y descartados. Nada que llegue al registro lleva la dirección, el secreto ni el
  cuerpo: solo el nombre del destino y el tipo de evento, y el redactor aprende de los destinos cargados y oculta además
  el token de las direcciones de webhooks de Discord.
