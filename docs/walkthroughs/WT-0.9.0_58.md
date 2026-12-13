# WT-0.9.0_58: comandos integrados a la vista y prefijo fijo

## Contexto

El autor pidió que la tabla de comandos muestre los que trae SYON, que los de los widgets se vean con `!` y que ese
símbolo no se pueda cambiar.

## Cambios por capa

- `syon-storage-toml`: el prefijo es siempre `!`; `[chat] prefix` se acepta y se descarta.
- `syon-ui`: la tabla de comandos añade, en solo lectura, los de música, widgets y `!gif`, con su estado; el campo de
  comando de cada widget muestra `!` fijo.
- `syon-engine`: expone el rol mínimo de `!gif` para la tabla.

## Fuera de alcance

La voz (TTS) no tiene comandos de chat: lee los mensajes según sus ajustes.

## Verificación

`cargo fmt --all` aplicado. **No ejecutado, lo ejecuta el autor:** compilación, clippy, pruebas, `docs-check`,
`arch-check`, `deny` y `machete`.
