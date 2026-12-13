# WT-0.9.0_62: comando `!tts`

## Contexto

El autor pidió que la voz pueda leer solo lo que se pida con `!tts <texto>`, con un interruptor en la pantalla de Voz.

## Cambios por capa

- `syon-app` y `syon-storage-toml`: ajuste `[tts] use_command`, apagado por defecto.
- `syon-engine`: con el ajuste activo solo se lee lo que sigue a `!tts`; la voz queda siempre suscrita al chat para que
  el cambio se aplique sin reiniciar.
- `syon-ui`: interruptor en la pantalla de Voz y `!tts` entre los comandos integrados.

## Notas

- El rol mínimo, las plataformas, los usuarios ignorados y las frases bloqueadas siguen aplicando.
- La voz tiene que estar activada (`[tts] enabled`). No hace falta `read_chat`.
- Para usarlo desde la propia cuenta hace falta `read_own_messages`.

## Verificación

`cargo fmt --all` aplicado. **No ejecutado, lo ejecuta el autor:** compilación, clippy, pruebas, `docs-check`,
`arch-check`, `deny` y `machete`.
