# WT-0.4.2_04: identidad propia de Kick

## Contexto

El conector de Kick comparaba el autor de cada chat con el id del **canal**, que no es el id del usuario que
autorizó la sesión, y arrancaba antes de que la sesión existiera. El diseño 007, aceptado el 2026-11-28 sin
cambios, lo corrige: `is_self` se decide con el id de la cuenta de la sesión, obtenido de la API de Kick.
Cierra el pendiente P1.

## Cambios por capa

- `syon-platform-kick`:
  - `KickApi::current_user_id` lee `data[0].user_id` de `GET /users` (permiso `user:read`, ya concedido).
  - `OwnUserId` es una celda compartida con el id de la cuenta. `KickChannel` la lleva y el conector la lee en
    cada publicación en lugar de pasar el id del canal. Vacía, `is_self` es `None`.
  - `resolve_own_user_id` rellena la celda en segundo plano: renueva el token una vez ante un 401 y reintenta
    con espera creciente hasta 5 intentos; si no lo consigue, avisa en el registro y la deja vacía.
  - Los helpers de sesión de las pruebas (`MemoryStore`, `restored_tokens`) pasan a `test_support` y los
    usan el emisor y la nueva tarea.
- `syon-engine`: `start_kick` crea la celda y `register_kick_sender` lanza la tarea con la sesión recuperada.
  Sin sesión la celda queda vacía.
- Documentación: el diseño 005 (§3) y el README del crate de Kick ya no dicen que la identidad propia se
  compara con el id del canal, y recogen que `sender.id` es lo que manda el feed (confirmado en vivo).

## Parches

- `0001-docs-designs-aceptar-el-dise-o-007-de-identidad-prop.patch`
- `0002-feat-kick-id-del-usuario-autorizado-y-celda-de-ident.patch`
- `0003-feat-kick-tarea-que-identifica-la-cuenta-de-la-sesi-.patch`
- `0004-feat-engine-identificar-la-cuenta-de-Kick-al-registr.patch`
- `0005-docs-walkthrough-cerrar-la-identidad-propia-de-Kick.patch`

Hay que aplicarlos juntos: con solo el 0002 la celda queda vacía y los comandos de Kick no responderían hasta
que el 0004 la rellene.

## Archivos afectados

- `crates/syon-platform-kick/src/` (`api.rs`, `connector.rs`, `identity.rs` nuevo, `lib.rs`, `sender.rs` y
  `test_support.rs`) y su `README.md`
- `crates/syon-engine/src/engine.rs` y `platforms.rs`
- `docs/designs/` (005, 007 y el índice), `docs/estado.md` y este walkthrough

## Verificación

- Pruebas nuevas: `GET /users` (lee el id, rechaza cuerpos sin id válido, distingue 401 y otros rechazos),
  la celda, la tarea de identidad (éxito, 401 con refresco, fallo pasajero, rendición tras 5 fallos y cuerpo
  sin id), el conector (`None` antes de conocer la identidad, `Some(true)` para la cuenta y `Some(false)` para
  otro autor aunque su id coincida con el del canal) y el engine (la celda empieza vacía con `channel_id`).
- `./validar.sh` más `cargo deny` y `cargo machete` sobre un clon limpio de `origin/master` con los parches
  aplicados con `git am` sin `-3` y su propio `target`. Solo en Linux.
- **Confirmado en vivo por el autor el 2026-11-28 (P10):** con la aplicación real, un `!p` escrito a mano desde
  la cuenta de la sesión no respondió ni en Kick ni en Twitch, y uno de otra cuenta sí respondió en las dos. No se
  revisó el registro, así que la forma de `GET /users` (`data[0].user_id`) se da por buena por el comportamiento.

## Riesgos conocidos

- Si `GET /users` responde con otra forma, el lector rechaza la respuesta, la tarea se rinde tras 5 intentos y
  los chats de Kick no disparan comandos hasta corregirlo; el aviso del registro lo deja a la vista. En la prueba en
  vivo no hizo falta, porque la identidad se resolvió.
- Si se inicia sesión con otra cuenta con la aplicación en marcha, la celda conserva el id anterior hasta
  reiniciar. Hoy `syon run` arranca una sola vez; la interfaz de F9 deberá volver a resolverlo (pendiente P11).
- El `channel_id` de los ajustes ya no afecta a la identidad; sigue usándose para conectar al feed.
