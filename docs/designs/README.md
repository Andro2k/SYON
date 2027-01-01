# Documentos de diseño

Un documento por funcionalidad o fase, escrito **antes** de implementarla. Un
diseño no se borra: si cambia, se corrige y se anota el motivo. Las decisiones
que implican adoptar una dependencia o fijar una regla duradera terminan en un
ADR (ver [docs/adr](../adr/README.md)).

Estados: `Propuesta` · `Aceptado` · `Implementado` · `Descartado`.

- `Propuesta`: el autor aún no ha aprobado el diseño.
- `Aceptado`: el diseño está aprobado y su implementación puede comenzar o seguir en curso.
- `Implementado`: se completaron el plan y los criterios de salida del diseño. Una verificación
  externa o en vivo que falte se anota en `docs/estado.md` y no cambia este estado.
- `Descartado`: el autor decidió no implementar el diseño.

El campo `Estado` de cada diseño y su fila en esta tabla se actualizan juntos y deben coincidir.
Este estado describe el diseño y su implementación; el avance de cada fase y sus verificaciones
pendientes se mantiene en `docs/estado.md`.

## Ciclo de vida

Un diseño va antes del código y, si adopta una dependencia o fija una regla duradera, termina en un ADR.

```mermaid
stateDiagram-v2
    direction LR
    [*] --> Propuesta: se escribe antes de implementar
    Propuesta --> Aceptado
    Propuesta --> Descartado
    Aceptado --> Implementado
    Implementado --> [*]
    Descartado --> [*]
```

```mermaid
flowchart LR
    disenio["Diseño"]:::app -->|"se implementa"| codigo["Código y parches"]:::adp
    disenio -->|"adopta una dependencia o fija una regla duradera"| adr["ADR"]:::eng

    classDef dom fill:#e9d8fd,stroke:#6b46c1,color:#1a202c
    classDef app fill:#bee3f8,stroke:#2b6cb0,color:#1a202c
    classDef adp fill:#c6f6d5,stroke:#2f855a,color:#1a202c
    classDef eng fill:#feebc8,stroke:#c05621,color:#1a202c
    classDef bin fill:#e2e8f0,stroke:#4a5568,color:#1a202c
    classDef ext fill:#fed7d7,stroke:#c53030,color:#1a202c
    classDef todo fill:#f7fafc,stroke:#718096,color:#1a202c,stroke-dasharray:5 5
```


| Diseño | Título | Fase | Estado |
|--------|--------|------|--------|
| [001](001-nucleo-dominio-eventos.md) | Núcleo: dominio, bus de eventos, configuración y logging | F1 | Implementado |
| [002](002-plataformas-kick-twitch.md) | Plataformas: Kick y Twitch | F2 | Implementado |
| [003](003-arranque-de-plataformas-y-binario.md) | Arranque de plataformas y binario | F2 | Implementado |
| [004](004-chat-unificado-y-envio.md) | Chat unificado y envío de mensajes | F3 | Implementado |
| [005](005-comandos-filtros-antispam.md) | Comandos, filtros y antispam | F3 | Implementado |
| [006](006-tts.md) | TTS con Kokoro: voz local para el chat | F4 | Implementado |
| [007](007-identidad-propia-de-kick.md) | Identidad propia de Kick | F3 | Implementado |
| [008](008-recompensas.md) | Recompensas: medios asociados a los canjes, overlay y miniaturas | F5 | Implementado |
| [009](009-servidor-de-overlays.md) | Servidor de overlays: recompensas, chat, música y widgets | F6 | Implementado |
| [010](010-tts-sherpa-onnx-integrado.md) | TTS integrado: Sherpa-ONNX y Kokoro empaquetados | F4 | Implementado |
| [011](011-musica-y-playlists.md) | Música y playlists: cliente propio de YouTube sin yt-dlp, cola, playlists y overlay de música | F7 | Implementado |
| [012](012-tts-supertonic-3.md) | TTS con Supertonic-3: sustituir Kokoro sobre Sherpa-ONNX | F4 | Implementado |
| [013](013-cli-tui-interactiva.md) | CLI interactiva tipo TUI para `syon run` | Transversal | Implementado |
| [014](014-webhooks-salientes.md) | Webhooks salientes: destinos, firma, cola con dos carriles y reintentos | F8 | Implementado |
| [015](015-verificacion-y-limpieza-del-prototipo.md) | Verificación unificada del workspace y retirada del prototipo Kick | Transversal | Implementado |
| [016](016-interfaz-gpui-kit.md) | Interfaz de escritorio con GPUI Kit: arquitectura, pantallas, spike y plan de parches | F9 | Aceptado |
| [017](017-sesion-y-po-token-de-youtube.md) | Sesión de YouTube Music y PO token con un webview de Windows (solo en papel, por si el registro de P66 lo pide) | F7 | Propuesta |
| [018](018-gifs-de-giphy-en-el-chat.md) | Comando `!gif` con GIPHY en el chat | Transversal | Implementado |
| [019](019-registro-y-reportes.md) | Pantallas de Registro y Reportes | F9 | Aceptado |
| [020](020-distribucion.md) | Distribución: instalador con Inno Setup y actualizador propio | F10 | Aceptado |
| [021](021-overlay-de-chat.md) | Overlay de chat | F6 | Implementado |
| [023](023-overlay-de-musica.md) | Overlay de música | F6 | Implementado |
| [022](022-voces-de-windows.md) | Voces de Windows y de Edge como motores alternativos | F4 | Implementado |
| [024](024-widgets-de-tiempo.md) | Widgets de tiempo | F6 | Implementado |
| [025](025-pantalla-de-voz.md) | Pantalla de Voz | F9 | Aceptado |
| [026](026-widgets-de-datos.md) | Widgets de datos | F6 | Implementado |
| [027](027-widgets-de-mensajes.md) | Widgets de mensajes y emotes | F6 | Implementado |
| [028](028-twitch-como-cliente-publico.md) | Twitch como cliente público con PKCE | F10 | Propuesto |
| [029](029-acerca-de-y-actualizaciones.md) | «Acerca de» y actualizaciones | F9, F10 | Aceptado |
| [030](030-importar-configuracion-de-minikick.md) | Importar la configuración de MiniKick | F9 | Implementado |
| [031](031-mensajes-periodicos.md) | Mensajes periódicos (temporizadores de chat) | F3, F9 | Aceptado |
| [032](032-recarga-de-overlays-con-obs.md) | Recarga de overlays con el WebSocket de OBS | F6, F9 | Aceptado |
