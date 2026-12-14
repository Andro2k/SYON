# WT-0.9.0_63: el streamer puede usar los comandos

## Contexto

El autor pidió poder usar los comandos desde su propia cuenta. Música, `!gif`, `!tts` y los comandos propios la
ignoraban; los widgets ya la admitían.

## Cambios

- `syon-engine`: `may_give_commands` admite la cuenta propia solo cuando el mensaje empieza por `!`, de modo que las
  respuestas automáticas de SYON no vuelven a disparar nada.
- Los comandos de widget dejan en el registro si se atendieron o se ignoraron.

## Pendiente

El autor informa de que los comandos de widget no funcionan y de que no ve los de música en la tabla. No se ha
reproducido: el código los incluye. Hace falta el registro de una ejecución.

## Verificación

`cargo fmt --all` aplicado. **No ejecutado, lo ejecuta el autor:** compilación, clippy, pruebas, `docs-check`,
`arch-check`, `deny` y `machete`.
