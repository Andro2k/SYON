# WT-0.9.0_82: overlay de chat con avatares, GIF y controles

## Contexto

Segunda parte del [diseño 021](../designs/021-overlay-de-chat.md). Incluye el overlay de `!gif`, pendiente del
[diseño 018](../designs/README.md) y reasignado por el autor.

## Cambios por capa

- Aplicación: ajustes nuevos del chat y eventos de ajustes, avatar y GIF.
- Adaptadores: `[overlay.chat]` en TOML, JSON y página.
- Motor: publica ajustes, avatares y GIF.
- Interfaz: controles en la pestaña Overlay del chat.

## Parches

0001 overlay (aplicación y motor), 0002 interfaz, 0003 este walkthrough.

## Archivos afectados

`crates/syon-{app,storage-toml,overlay-http,engine,ui}`, `assets/i18n/es/chat.ftl`, `docs/`.

## Verificación

- `cargo check --all-targets --ignore-rust-version` de `syon-app`, `syon-storage-toml` y `syon-overlay-http` con Rust 1.97: correcto.
- `syon-engine` y `syon-ui`: no ejecutado: lo ejecuta el autor.
- Pruebas, clippy, docs-check, arch-check y `cargo xtask verify`: no ejecutado: lo ejecuta el autor.

## Riesgos conocidos

El motor y la interfaz están sin compilar. Una URL de OBS con `platforms=` o `commands=` sigue mandando sobre el panel.
El GIF necesita la clave de GIPHY.

## Firma

Firmado: Claude-D · 2026-12-14 · base 04b446e · parches 0001 a 0003 · parcial: sin compilar motor e interfaz
# WT-0.9.0_82: velocidad y pasos de la voz, y propuesta de motor ligero

## Contexto

El autor no podía cambiar los pasos desde la interfaz para medir el coste, y quiere una alternativa a Supertonic.

## Cambios por capa

- `syon-tts-supertonic`: velocidad y pasos viajan con la voz elegida y se aplican a la frase siguiente. El registro
  anota caracteres, milisegundos y pasos de cada frase, sin el texto.
- `syon-engine`: `save_tts_tuning` y aplicación al recargar.
- `syon-ui`: dos deslizadores en Voz; se guarda al soltar.
- Documentación: diseño 022 y ADR-0051, pendientes de revisión. No hay código del motor de Windows.

## Verificación

`cargo fmt --check`, `cargo clippy -p syon-ui -p syon-engine -p syon-tts-supertonic --all-targets -- -D warnings` y
`cargo xtask docs-check`. No se ejecutaron pruebas ni se midió la voz.

Firmado: Claude-C · 2026-12-14 · base 1c98457 · parches 0001 y 0002 · parcial: falta medir (P109) y aceptar el diseño (P110)
