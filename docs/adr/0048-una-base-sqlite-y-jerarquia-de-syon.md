# ADR-0048: una sola base SQLite y nueva jerarquía de `~/.SYON`

- Estado: Propuesto (lo acepta el autor al integrar el [issue #16](https://github.com/Andro2k/SYON/issues/16))
- Fecha: 2026-12-13

## Contexto

`data/` mezclaba tres bases SQLite para nueve tablas, el registro, configuración del usuario y un secreto suelto. La
caché repartía la voz en dos carpetas y los temas de la aplicación se copiaban a la carpeta de temas del usuario.

## Decisión

1. Música, recompensas y widgets comparten `data/syon.sqlite3`, con prefijo de tabla por dominio y un solo
   `user_version`. Los avatares siguen en `cache/avatars.sqlite3`.
2. `config/` guarda lo que edita el usuario (`settings.toml`, `webhooks.toml`, `themes/`), `data/` el estado y las
   credenciales, `cache/` lo que se puede reinstalar y `logs/` el registro.
3. El token del overlay es la sección `[overlay]` de `credentials.toml`.
4. La caché usa `emotes/`, `gifs/` y `tts/{model,voices,clips}`.
5. Los temas de la aplicación se cargan en memoria.
6. La migración corre en cada arranque y en las órdenes que no arrancan el engine. Se decide por archivo antiguo y no
   por la ausencia de `syon.sqlite3`: así una base que falla se reintenta sin bloquear a las demás. Nunca sobrescribe
   datos ni respaldos.

Sustituye las rutas que dan los ADR-0009, 0023, 0035, 0041 y 0044.

## Consecuencias

- Una base dañada afecta ahora a música, recompensas y widgets a la vez.
- No hay vuelta atrás automática: una versión anterior de SYON no encuentra los datos movidos. Las bases quedan en
  `*.bak`.
- Si una base antigua no se pudo migrar y después se escriben datos nuevos de ese dominio, hay que recuperarla a mano.
- `webhooks.toml` lleva secretos y ahora está en `config/`: no conviene compartir esa carpeta entera.
- La carpeta del modelo en caché ya no lleva la versión en el nombre; cambiar de modelo exigirá comprobarla.
