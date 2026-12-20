# WT-0.10.1_30: Notificaciones recolocadas, botones del Registro y más avisos

## Contexto

Petición del autor (2026-12-20) con dos capturas: la pantalla de Notificaciones estaba mal colocada, los botones «Copiar» y
«Reportar» del Registro debían ir junto a la línea elegida y varias pantallas cambiaban, añadían o borraban algo sin
dejar aviso arriba a la derecha. Base: `f1fe59c` (`ui/design-system`).

## Parches

- `19fe2d8`: `docs(estado): tomar el frente de avisos y recolocación de pantallas de la interfaz`.
- `0086b84`: `fix(ui): recolocar la cabecera y los márgenes de Notificaciones`.
- `a219779`: `feat(ui): avisos de webhooks, temporizadores, voces, música, recompensas y conexión`.
- `04dacd4`: `feat(ui): avisos al enviar, guardar o fallar un reporte`.
- `1c58e60`: `refactor(ui): mover Copiar y Reportar al detalle de la línea del Registro`.

## Cambios por capa

- **`syon-ui` (`views/notifications.rs`):** el botón «Vaciar todas» va en la fila del título; el texto y el contador ocupan
  todo el ancho; la pantalla lleva `px_4`/`pb_4` como Comandos y Recompensas.
- **`syon-ui` (`toasts.rs`, `models.rs`):** variantes nuevas de `Toast` y comparadores `webhook_changes`, `timer_changes` y
  `voice_changes` (comparten `toggle_changes`). `UiState::apply` avisa de: webhooks (crear, editar, activar, desactivar,
  eliminar y resultado de la prueba), temporizadores (al recargar `settings.toml`), voces (bajada, borrado y fallo), cada
  orden de música (`MusicFeedback`), fallo al guardar una recompensa y desconexión de una plataforma. La primera lectura
  de una lista no cuenta como cambio.
- **`syon-ui` (`views/mod.rs`, `views/reports.rs`):** `push_toast` y avisos de reporte enviado, guardado y fallido.
- **`syon-ui` (`views/logs.rs`):** «Copiar» y «Reportar esta línea» pasan al panel de la línea elegida, abajo a la derecha.
  «Copiar» copia solo esa línea y avisa. Se quita el import `Disableable`, que ya no se usa.
- **Textos:** claves `toast-*` nuevas en `notifications.ftl`; `logs-copy` pasa a «Copiar esta línea».

## Decisiones

- Los avisos salen del modelo (comparando listas) donde el cambio pasa por `UiState`; solo copiar y reportes se avisan
  desde la vista.
- Dejan de copiarse «todas las líneas visibles» cuando no había ninguna elegida: el botón vive en el panel de la línea.
- No se avisa de temas, idioma ni de la disposición de widgets: el cambio ya se ve al instante y llenaría la esquina.

## Archivos afectados

`crates/syon-ui/src/{toasts.rs,models.rs,shell.rs,views/mod.rs,views/logs.rs,views/notifications.rs,views/reports.rs}`,
`assets/i18n/es/{notifications,logs}.ftl` y `docs/`.

## Verificación ejecutada

- No ejecutado: `cargo fmt`, `clippy`, `test` ni `docs-check`/`arch-check` (el entorno no tiene toolchain de Rust ni GPUI;
  la compilación y las pruebas las hace el autor).
- Pruebas nuevas en `toasts.rs` (comparadores, tono y textos de todos los avisos) y prueba de conexión ampliada en
  `models.rs`.
- `cargo xtask verify`: no ejecutado, lo ejecuta el autor.

## Riesgos conocidos

- Sin compilar: puede haber algún error de tipos o de formato (`cargo fmt`) que corregir.
- Cada orden de música deja un aviso; si resulta ruidosa se acota a playlists y fallos.

## Firma

Firmado: Claude-D · 2026-12-20 · base f1fe59c · parcial (sin compilar)
