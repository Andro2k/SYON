# WT-0.6.0_01: diseño 009 del servidor de overlays, F6

## Contexto

F6 del [roadmap](../roadmap.md) pide un servidor de overlays con alertas, chat, música y widgets. El autor
indicó el 2026-11-30 que SYON **no** necesita las alertas de seguimiento ni las demás alertas de eventos, y que los
otros overlays sí. Antes de proponer nada se leyó el código de MiniKick (`e4d7502`): el servidor
(`backend/services/overlay/`), las páginas (`assets/overlays/`), los widgets y sus pruebas. Base: `origin/master`
en `c8c9f77`.

## Cambios

- **[Diseño 009](../designs/009-servidor-de-overlays.md)**, en estado «Propuesta»: qué hace MiniKick pieza por
  pieza y qué no se copia; el modelo de eventos y el puerto `OverlayPublisher` de `syon-app`; el crate
  `syon-overlay-http` (token, comprobación de `Host`, medios por identificador, WebSocket por tema, colas acotadas);
  las seis páginas; el `WidgetService` del engine; los ajustes `[overlay]`; `syon overlay urls|token`; un plan de
  diez parches y el criterio de salida.
- **Fuera por decisión del autor:** alertas de seguidores, suscripciones, regalos y raids. Se anotó en la paridad.
  El overlay de recompensas (canjes con medio, diseño 008) se **mantiene**: queda como D1 para que el autor lo confirme.
- **Hallazgo que condiciona el diseño:** `ChatMessage` no lleva emotes ni color. El chat y la explosión de emotes
  los necesitan, y obtenerlos exige cambiar el dominio y los dos traductores (D5).
- **Otro hallazgo:** los comandos de F3 ignoran los mensajes propios y solo responden con texto; el temporizador y el
  cronómetro necesitan actuar y que el propio streamer pueda usarlos, así que son un servicio aparte.
- `docs/designs/README.md` (índice), `docs/requirements/paridad.md` (filas de overlays y widgets) y `docs/estado.md`
  (frente, viñeta de F6 y los pendientes P36 y P37).

Nueve decisiones quedan para el autor (D1 a D9, sección 14 del diseño).

## Parches

- `0001-docs-estado-tomar-F6-el-dise-o-009-del-servidor-de-o.patch`: la fila del frente.
- `0002-docs-design-proponer-el-dise-o-009-del-servidor-de-o.patch`: el diseño, el índice y la paridad.
- `0003-docs-walkthrough-cerrar-el-dise-o-009-con-WT-0.6.0_0.patch`: este walkthrough y el cierre de `docs/estado.md`.

## Archivos afectados

`docs/designs/009-servidor-de-overlays.md`, `docs/designs/README.md`, `docs/requirements/paridad.md`,
`docs/estado.md` y `docs/walkthroughs/WT-0.6.0_01.md`.

## Verificación ejecutada

- `cargo xtask docs-check` sin problemas, con Rust 1.91.1 y los tres parches aplicados con `git am` sobre un clon
  limpio de `origin/master`.
- Se comprobó en el código de `tungstenite` 0.26.2 y `tokio-tungstenite` 0.26.2 (descargados con `cargo fetch`) que
  `derive_accept_key` y `WebSocketStream::from_raw_socket` son públicos, que es lo que el diseño necesita para hacer
  el handshake sin dependencias nuevas. No se compiló ningún prototipo.
- No hay código: `fmt`, `clippy`, `test`, `arch-check`, `deny` y `machete` no se ejecutaron porque ningún parche
  toca Rust ni dependencias.

## Límites

- **No se ejecutó MiniKick ni OBS.** Todo lo de MiniKick sale de leer su código.
- **El límite de seis conexiones HTTP/1.1 por origen de Chromium** y si OBS lo comparte entre fuentes de navegador
  **no se verificó**. Es el motivo de preferir WebSocket a SSE (D3) y se contrasta en vivo.
- Las URL de los CDN de emotes de Kick y de Twitch salen del código de MiniKick, **no de su documentación oficial**.
- El diseño 008 (sección 7 y D3) llama «diseño 009» a la gestión remota de recompensas. Este diseño toma ese número
  por ser el siguiente libre; no se editó el 008 porque su frente es de otra etiqueta. Quien lo retome debe
  cambiar esa referencia.

## Firma

Firmado: Claude-B · 2026-11-30 · base c8c9f77 · parches 0001 a 0003 · concluido (el diseño está entregado; su aceptación y el código quedan en P36 y P37)
