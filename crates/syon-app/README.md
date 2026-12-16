# syon-app

Puertos (traits) y casos de uso de SYON. Define lo que el núcleo necesita del
exterior sin saber cómo se obtiene: por dónde entran los eventos y dónde se
guardan los ajustes. Solo depende de [`syon-domain`](../syon-domain/README.md)
(ver [ADR-0003](../../docs/adr/0003-arquitectura-hexagonal-workspace.md) y el
[diseño 001](../../docs/designs/001-nucleo-dominio-eventos.md), sección 5).

## Cómo se conecta

`syon-app` solo declara lo que el núcleo necesita del exterior; cada puerto lo implementa un adaptador en otro crate. Así el núcleo no sabe de TOML, de HTTP ni de audio.

```mermaid
flowchart LR
    domain["syon-domain"]:::dom
    subgraph puertos["syon-app: puertos"]
        EventSink["EventSink"]:::app
        SettingsStore["SettingsStore"]:::app
        CredentialStore["CredentialStore"]:::app
        PlatformConnector["PlatformConnector"]:::app
        ChatSender["ChatSender"]:::app
        TtsEngine["TtsEngine"]:::app
        AudioPlayer["AudioPlayer"]:::app
    end
    puertos --> domain
    Bus["EventBus<br/>syon-engine"]:::eng -.->|"implementa"| EventSink
    Settings["TomlSettingsStore<br/>syon-storage-toml"]:::adp -.->|"implementa"| SettingsStore
    Creds["TomlCredentialStore<br/>syon-storage-credentials"]:::adp -.->|"implementa"| CredentialStore
    KConn["KickConnector<br/>syon-platform-kick"]:::adp -.->|"implementa"| PlatformConnector
    TConn["TwitchConnector<br/>syon-platform-twitch"]:::adp -.->|"implementa"| PlatformConnector
    KSend["KickChatSender<br/>syon-platform-kick"]:::adp -.->|"implementa"| ChatSender
    TSend["TwitchChatSender<br/>syon-platform-twitch"]:::adp -.->|"implementa"| ChatSender
    Voz["SupertonicEngine<br/>syon-tts-supertonic"]:::adp -.->|"implementa"| TtsEngine
    Rodio["RodioPlayer<br/>syon-tts-rodio"]:::adp -.->|"implementa"| AudioPlayer

    classDef dom fill:#e9d8fd,stroke:#6b46c1,color:#1a202c
    classDef app fill:#bee3f8,stroke:#2b6cb0,color:#1a202c
    classDef adp fill:#c6f6d5,stroke:#2f855a,color:#1a202c
    classDef eng fill:#feebc8,stroke:#c05621,color:#1a202c
    classDef bin fill:#e2e8f0,stroke:#4a5568,color:#1a202c
    classDef ext fill:#fed7d7,stroke:#c53030,color:#1a202c
    classDef todo fill:#f7fafc,stroke:#718096,color:#1a202c,stroke-dasharray:5 5
```

`cargo xtask arch-check` hace cumplir que `syon-app` solo dependa de `syon-domain`.

Colores: morado, dominio · azul, puertos de `syon-app` · verde, adaptadores · naranja, engine · gris, binario · rojo, sistemas externos. Línea discontinua: relación que aún no existe o que solo implementa un puerto.


El diagrama muestra los puertos de plataforma y voz; hay además puertos para recompensas, música, overlays, webhooks,
imágenes, widgets y actualizaciones, todos en `src/`.

## Qué hace

- `EventSink`: puerto por el que las plataformas entregan eventos.
- `SettingsStore` y `SettingsError`: puerto de lectura y escritura de ajustes.
- `Settings`, `LoggingSettings`, `ChatSettings` y `ChatCommand`: modelo plano de ajustes de registro,
  conexiones, comandos, filtros por usuario/texto, destinos y antispam (enfriamiento de comando,
  respuesta idéntica y ritmo por plataforma). No serializa ni conoce TOML.
- `classify_music_query`, `Track`, `MusicQueue` y `MusicSettings`: la lógica pura de la música (diseño 011). Clasifica
  lo que escribe un espectador (búsqueda o vídeo de YouTube, y rechaza cualquier otro enlace), y lleva la cola con
  sus límites, el enfriamiento por persona y el historial. Sin red, sin disco y con el instante como argumento.

## Qué no hace

- No implementa ningún puerto: el bus vive en `syon-engine` y el formato TOML en
  `syon-storage-toml`.
- No conoce ningún formato de archivo ni de red; no usa `serde`.
- No es asíncrono: `EventSink::publish` es una llamada que nunca espera.
- No tiene dependencias externas.

## API pública

| Elemento | Para qué sirve |
|----------|----------------|
| `EventSink` | `publish(&self, Event)`; no bloquea y se comparte entre hilos |
| `SettingsStore` | `load` y `save` de los ajustes del usuario |
| `SettingsError` | `Io` (acceso al archivo) o `Invalid` (contenido inválido), con la ruta |
| `Settings` | Versión de esquema y secciones de ajustes, incluida la configuración inerte del chat |
| `LoggingSettings` | Nivel del archivo de log (`LogLevel`, por defecto `Info`) |
| `classify_music_query` | Reduce el texto de un espectador a `MusicQuery::Search` o `MusicQuery::Video(VideoId)`, o dice por qué no sirve (`QueryError`) |
| `MusicQueue` | Cola de música con límites (`MusicLimits`), enfriamiento por persona, historial en memoria y `check_request`, `enqueue`, `start_next` y `finish_current` |
| `MusicSettings` | Ajustes `[music]` (apagada por defecto) y los nombres de sus comandos (`MusicCommandNames`) |
| `UiSettings` | Ajustes `[ui]` (ADR-0044): tema, idioma (`UiSettings::SYSTEM` o un valor concreto) y si SYON sigue en segundo plano al cerrar la ventana |
- `WebhookEndpoint`, `WebhookEvent`, `WebhookEventType`, `DeliveryResponse` y los puertos `WebhookSender` y
  `WebhookEndpointStore`: el modelo de los webhooks salientes (diseño 014). Valida un destino (`http` o `https` con host,
  Discord solo por `https` y sin firma, al menos un evento y una plataforma), clasifica una respuesta para decidir si
  se reintenta, comprueba una lista entera (`validate_endpoints`: sin identificadores ni nombres repetidos) y oculta la
  dirección y el secreto en `Debug`. Formatear, firmar y enviar es del adaptador.
