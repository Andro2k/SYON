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
