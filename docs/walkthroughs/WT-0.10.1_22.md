# WT-0.10.1_22: temporizadores de chat (diseño 031), reglas, almacenamiento y engine

## Contexto

El autor pidió implementar los temporizadores de la rama `ui/design-system` (P137, [diseño 031](../designs/031-mensajes-periodicos.md),
aceptado). Esta entrega cubre los parches 1 a 3 del plan del diseño; la pantalla y el importador quedan pendientes.
Base: `80a1331`.

## Cambios por capa

- **`syon-app`**: `ChatTimer` con su validación (nombre único, 1 a 5 mensajes de hasta 500 caracteres, intervalo de 1 a
  1 440 minutos, 0 a 1 000 líneas, al menos una plataforma, hasta 10 temporizadores) y `TimerClock`, que decide cuándo toca
  enviar, rota los mensajes y espera 30 s para reintentar tras un fallo. `ChatSettings` gana `timers`.
- **`syon-storage-toml`**: `[[chat.timers]]` en `settings.toml`. Sin la sección, lista vacía y no se escribe nada, así que
  `schema_version` no cambia. `platforms` ausente significa las dos; un temporizador inválido descarta `[chat]` con el motivo.
- **`syon-engine`**: `timers.rs` (tablero de cuentas y `TimerStatus`) y el trabajador de chat, que despierta cada 5 s, cuenta
  las líneas de personas sin los ecos de SYON y envía por `ChatHandle`. Reutiliza la espera entre mensajes propios de
  `ChatAutomation` (`take_send_slot`). `Engine::save_timers` y `Engine::timer_status` quedan listos para la pantalla;
  `save_chat_rules` conserva los temporizadores del archivo.

## Parches

0001 `docs(repo)` reserva del frente · 0002 `feat(app)` · 0003 `feat(storage)` · 0004 `feat(engine)` · 0005 `docs(walkthrough)`.

## Archivos afectados

`crates/syon-app/src/{timers.rs,settings.rs,lib.rs}`, `crates/syon-storage-toml/src/{format.rs,store.rs}`,
`crates/syon-engine/src/{timers.rs,commands.rs,engine.rs,lib.rs}`, `docs/estado.md` y este walkthrough.

## Verificación

- `syon-app`: `fmt`, `clippy --all-targets -D warnings` y `test` en verde (219 pruebas, 12 nuevas de `timers`).
- `syon-storage-toml`: `fmt`, `clippy --all-targets -D warnings` y `test` en verde (64 pruebas, 4 nuevas).
- `syon-engine`: **no se pudo compilar aquí** (el `build.rs` de `sherpa-onnx-sys` descarga su biblioteca y la red del entorno
  lo impide). `timers.rs` y `commands.rs` se probaron en un crate aparte con `syon-app` y `syon-domain`: 27 pruebas en
  verde, 10 nuevas. `engine.rs` (trabajador, `send_due_timers`, `save_timers`, `timer_status`) está sin compilar ni
  probar ni pasar por `clippy`.
- `cargo xtask docs-check`, `arch-check`, `cargo xtask verify`, `deny` y `machete`: no ejecutados (`verify` lo ejecuta el autor).

## Riesgos conocidos

- Hay que compilar `syon-engine` antes de aplicar: el punto más probable de fallo es `tokio::select!` con `continue` y
  `break` dentro del trabajador de chat.
- Un temporizador que no sale por ninguna plataforma se reintenta cada 30 s (decisión mía, no está en el diseño).
- El nombre admite hasta 40 caracteres (el diseño no fijaba el máximo).
- Las cuentas viven en memoria: al reiniciar SYON empiezan de nuevo; apagar un temporizador reinicia su cuenta.

## Pendiente

Pantalla «Temporizadores» (lista con interruptor, tiempo restante y plataformas; formulario de crear y editar) en `syon-ui`,
con su `timers.ftl`, sobre `Engine::save_timers` y `Engine::timer_status`; y la categoría de temporizadores del importador
(depende de P136). El diseño 031 sigue `Aceptado`.

## Firma

Firmado: Claude-C · 2026-12-19 · base 80a1331 · parches 0001 a 0005 · parcial: falta la pantalla (parche 4 del plan, anotado en P137) y compilar `syon-engine`
