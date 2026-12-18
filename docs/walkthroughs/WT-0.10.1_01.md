# WT-0.10.1_01: botón y aviso al actualizar

## Contexto

El autor comprobó la actualización de la 0.10.0 a la 0.10.1 y pidió dos cosas: un botón **Actualizar** en la esquina
cuando haya una versión nueva y un aviso al pulsarlo. Base: `7e574ff`.

## Cambios por capa

- **`syon-ui`:** `UpdateButton` en la esquina derecha de la barra superior: **Actualizar a X** cuando hay versión nueva
  y **Actualizando…** (apagado) mientras baja. En Windows instala; en el resto abre la página de la versión.
- **Avisos:** «Actualizando SYON» al pulsar y «No se pudo actualizar» si falla. Una búsqueda que falla no avisa.
- **`assets/i18n`:** textos del botón y de los avisos.

## Parches

0012 reserva, 0013 el cambio y 0014 este cierre.

## Archivos afectados

`crates/syon-ui` (`update_button.rs`, `shell.rs`, `models.rs`, `toasts.rs`, `lib.rs`), `assets/i18n/es/` y `docs/`.

## Verificación

- `cargo fmt --all --check`, `docs-check` y `arch-check`: correctos.
- `syon-ui` (con su prueba nueva de los avisos) y `verify`: no ejecutado: lo ejecuta el autor.

## Riesgos conocidos

No se vio en pantalla. Para verlo hace falta publicar una versión que lo incluya y otra mayor (P119).

## Firma

Firmado: Claude-B · 2026-12-17 · base 7e574ff · concluido
