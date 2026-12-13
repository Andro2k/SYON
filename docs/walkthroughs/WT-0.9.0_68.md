# WT-0.9.0_68: editar los comandos integrados

## Contexto

El autor pidió poder ajustar los comandos que trae SYON sin cambiar su nombre ni su respuesta, sin eliminarlos y sin
expresiones regulares.

## Cambios por capa

- `syon-app`: `BuiltinCommand` y `BuiltinRule`; `ChatSettings::builtins`.
- `syon-storage-toml`: `[[chat.builtins]]`, ausente mientras no se cambie nada.
- `syon-engine`: música, widgets, voz y `!gif` aplican activación, alias, roles, plataformas y espera. Música y widgets
  leen los cambios en caliente.
- `syon-ui`: las filas integradas tienen interruptor y edición; nombre y respuesta quedan bloqueados.

## Notas

- El streamer y el broadcaster pueden usar un comando activo sea cual sea el rol elegido.
- Desactivar en la tabla no apaga la función; si la función está apagada, el interruptor queda bloqueado.
- La pantalla de Widgets sigue permitiendo cambiar el nombre del comando de cada widget.

## Verificación

`cargo fmt --all` aplicado. **No ejecutado, lo ejecuta el autor:** compilación, clippy, pruebas, `docs-check`,
`arch-check`, `deny` y `machete`.
