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
- `AppPaths`: carpetas de configuración, datos y caché y las rutas de `settings.toml`, `syon.log` y
  `rewards.sqlite3` ([ADR-0009](../../docs/adr/0009-rutas-de-datos.md)). Es el único lugar que consulta el
  sistema operativo.
- Recompensas ([diseño 008](../../docs/designs/008-recompensas.md)): `Engine::start` lee `rewards.sqlite3` con
  [`syon-storage-sqlite`](../syon-storage-sqlite/README.md) y arranca el `RewardService`, un consumidor del
  bus que, al canjearse una recompensa con medio asociado, manda la alerta al overlay. Mientras no exista el
  overlay de F6, el overlay es `LogOverlay`, que solo registra la alerta. Un archivo ausente no se crea y uno
  ilegible se avisa en el registro y se arranca sin asociaciones, sin tocarlo. `Engine::reload_rewards` vuelve
  a leer el archivo sin parar el servicio, pero hoy nadie lo llama: un cambio lo aplica el siguiente arranque
  (decisión del autor, P39; la interfaz de F9 lo llamará). `Engine::observe_rewards` fija quién se entera del
  resultado de cada canje (`RewardOutcome`: sin asociación, archivo ausente, enviada al overlay…); `syon run`
  lo usa para decirlo por la consola.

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

## API pública

| Elemento | Para qué sirve |
|----------|----------------|
| `EventBus::new()` | Crea un bus; es barato de clonar y las copias comparten consumidores |
| `EventBus::subscribe(nombre, capacidad)` | Devuelve un `mpsc::Receiver<Arc<Event>>` propio; al soltarlo se retira |
| `EventBus::stats()` | `Vec<SubscriberStats>` de los consumidores activos |
| `impl EventSink for EventBus` | Punto de entrada de los productores |
| `AppPaths::from_system()` | Resuelve las carpetas con las convenciones del sistema; error `PathsError` si no hay carpeta personal |
| `AppPaths::under(raíz)` | Reparte `config`, `data` y `cache` bajo una raíz, sin consultar el sistema (pruebas) |
| `Engine::start(paths, versión)` | Lee los ajustes, inicia el registro y crea el bus; error `StartError` si el registro falla |
| `Engine::paths()`, `settings()`, `bus()` | Accesos a lo que el engine arrancó |
| `init_logging(&AppPaths, &LoggingConfig)` | Instala el registro y el hook de pánico; una sola vez por proceso (`LoggingError::AlreadyInitialized`) |
| `LoggingConfig::from_env(&LoggingSettings, versión)` | Nivel de los ajustes y filtro de `SYON_LOG`; sus campos son públicos para quien no use el entorno |
| `config_dir`, `data_dir`, `cache_dir`, `settings_file`, `log_file`, `credentials_file`, `rewards_file` | Accesos a las rutas resueltas |
| `Engine::reload_rewards()` | Vuelve a leer las asociaciones de recompensas y las aplica sin reiniciar; hoy nadie lo llama |
| `Engine::observe_rewards(observador)` | Fija el `RewardObserver` que recibe el evento y el `RewardOutcome` de cada canje; debe volver pronto |
| `home_dir()` | Carpeta personal (`Some` solo con `from_system`); la usa el registro para ocultarla |
