# ADR-0028: Un valor inválido de `settings.toml` descarta solo su sección

- Estado: Aceptada el 2026-12-01 por el autor (P18, opción B)
- Fecha: 2026-12-01

## Contexto

El [ADR-0010](0010-arranque-del-engine.md) trata un `settings.toml` inválido como un todo: el archivo se
aparta como `settings.toml.invalid` y el engine arranca con los valores por defecto. Con el TTS (F4) esa
regla se volvió cara: un `tts.queue_size = 500`, fuera de rango, descartaba también `[kick]` y `[twitch]`,
y el engine arrancaba sin canal ni plataformas activas por un error en una sección que no tiene que ver.

## Decisión

Un valor inválido descarta solo **su sección** (`logging`, `kick`, `twitch`, `chat`, `tts` u `overlay`):

- `SettingsStore::load` devuelve `SettingsLoad { settings, warnings }`, como `RewardStore::load` con
  `RewardsLoad`. Una sección inválida aparece con sus valores por defecto y deja un aviso en español que
  nombra la sección y la clave.
- Una sección se lee **entera o no se lee**: si falla cualquier clave, no se aplica ninguna de las demás de
  esa sección, para no arrancar con una mezcla que la persona no escribió.
- Siguen siendo un error del archivo entero, con el comportamiento del ADR-0010, el TOML mal formado, un
  archivo que no es UTF-8 y un `schema_version` ilegible: sin ellos no se sabe qué hay en el archivo ni si
  guardar es seguro ([ADR-0019](0019-guardado-con-esquema-mas-nuevo.md)).
- Con secciones descartadas, el engine **no** aparta el archivo: lo deja donde está con el resto de los ajustes
  válidos y lo **copia** como `settings.toml.invalid` (sustituyendo a una copia anterior), antes de que un
  guardado posterior reemplace la sección descartada por sus valores por defecto. Lo registra como aviso.
  Si la copia falla, no se escribe nada más y se avisa.

## Alternativas consideradas

| Alternativa | Por qué no |
|-------------|-----------|
| Mantener todo o nada (ADR-0010) | Un error en `[tts]` desconectaba Kick y Twitch |
| Negarse a arrancar con un valor inválido | Un archivo editado a mano impediría abrir SYON; ADR-0010 lo descartó |
| Descartar solo la clave inválida | Una sección a medias mezcla valores de la persona con los por defecto y no se puede razonar sobre ella; el mensaje de error además nombra una sola clave |
| Dejar `load` como estaba y añadir otro método | Dos caminos de lectura que pueden divergir; solo el engine lee `settings.toml` y el contrato queda explícito en el tipo |

## Consecuencias

- Quien llame a `load` y después a `save` con avisos pendientes sustituiría las secciones descartadas por sus
  valores por defecto. Hoy nadie guarda en producción; la interfaz (F9) deberá enseñar los avisos y conservar el
  archivo original, como hace el engine.
- Un `settings.toml` válido sigue sin producir avisos ni tocar el disco al arrancar.
- La sección `[overlay]` de F6 se lee así desde el principio (`overlay_section`): un límite fuera de rango, como
  un puerto inválido, la descarta sin afectar a las demás. Quien añada otra sección nueva la lee con su propia
  función `*_section` y `keep`, y queda aislada del resto sin más cambios.
- Cambia el puerto de `syon-app`: `SettingsStore::load` devuelve `SettingsLoad` en lugar de `Settings`.
