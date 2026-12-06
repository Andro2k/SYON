# Roadmap

Cada fase se hace como rebanada vertical y sigue el mismo ciclo: documento de
diseño en `docs/designs/NNN-*.md`, parches atómicos y walkthrough de cierre.
Una fase se cierra solo cuando se cumple su criterio de salida.

| Fase | Contenido | Criterio de salida |
|------|-----------|--------------------|
| F0 | Base del repo: workspace, toolchain, rustfmt/clippy, `deny.toml`, `docs/deps.md`, `cargo xtask docs-check`, CI, traslado del prototipo | `cargo build`, `clippy`, `fmt`, `test` y `docs-check` en verde en CI; `docs/` completo |
| F1 | Núcleo: tipos de dominio, bus de eventos, configuración y logging; test de dirección de dependencias entre crates (diseño: [001](designs/001-nucleo-dominio-eventos.md)) | Dominio sin dependencias de I/O y con pruebas; el test falla si un crate depende en sentido contrario |
| F2 | Plataformas: migrar Kick desde el prototipo y añadir Twitch; presupuesto de suscripciones por plataforma | Ambas plataformas entregan eventos al engine; `docs/architecture/` documenta cuántas suscripciones abre cada una |
| F3 | Chat unificado (1, 2 o todas las plataformas), comandos, filtros y antispam | Mismo flujo de chat que MiniKick con pruebas por plataforma |
| F4 | TTS | Motor(es) elegidos mediante ADR y detrás de un trait |
| F5 | Recompensas | Paridad con MiniKick |
| F6 | Servidor de overlays (alertas, chat, widgets) | Overlays visibles en OBS |
| F7 | Música y playlists | Paridad con MiniKick |
| F8 | Webhooks salientes | Entrega con reintentos |
| F9 | Interfaz con GPUI Kit (spike previo, ver [ADR-0005](adr/0005-ui-gpui-directo.md), [ADR-0036](adr/0036-gpui-kit-para-la-interfaz.md) y [diseño 016](designs/016-interfaz-gpui-kit.md)) | Criterios del spike cumplidos |
| F10 | Distribución: instalador y actualizador | Instalación y actualización probadas en Windows |

## Decisiones pendientes

- Elección definitiva de la UI: se valida en F9 (ADR-0005); GPUI Kit como forma de usar GPUI está aceptado, a validar con el spike, en el [ADR-0036](adr/0036-gpui-kit-para-la-interfaz.md).

## Decisiones tomadas

- Motor de TTS: solo Supertonic-3 local, dentro del proceso con Sherpa-ONNX
  ([ADR-0030](adr/0030-supertonic-3-sustituye-a-kokoro.md) y [ADR-0025](adr/0025-sherpa-onnx-integrado.md)); sustituye a
  Kokoro, que con Sherpa-ONNX 2.x no pronuncia el español, y a lo decidido en
  [ADR-0021](adr/0021-motores-de-tts-como-procesos-externos.md). edge-tts y Piper quedan diferidos. La voz se
  reproduce con `rodio` ([ADR-0022](adr/0022-reproduccion-de-audio-con-rodio.md)).
