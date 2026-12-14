# WT-0.9.0_81: rediseño del overlay de chat (primera parte)

## Contexto

Primer parche del [diseño 021](../designs/021-overlay-de-chat.md), pedido por el autor.

## Cambios por capa

- Adaptador (`syon-overlay-http`): chat con tarjetas, color y etiqueta por rol, marca de plataforma,
  hora de llegada, menciones resaltadas, emotes grandes cuando van solos y modo `?demo=1`.
- Documentos: diseño 021 y estado.

## Parches

0001 reserva, 0002 diseño, 0003 página, 0004 este walkthrough.

## Archivos afectados

`crates/syon-overlay-http/src/pages.rs`, `pages/chat.{html,css,js}`, `docs/`.

## Verificación

- `rustfmt --check` sobre `pages.rs` y `node --check` sobre `chat.js`: correctos.
- `cargo clippy`, `cargo test`, `docs-check`, `arch-check` y `cargo xtask verify`: no ejecutado: lo ejecuta el autor.

## Riesgos conocidos

No se ha visto en OBS. Aún no hay avatares reales ni ajustes en la aplicación.

## Firma

Firmado: Claude-D · 2026-12-14 · base 9e56c0b · parches 0001 a 0004 · parcial: pruebas sin ejecutar y parches 2 a 4 del diseño 021, anotados en docs/estado.md
