# Diseño 007: identidad propia de Kick

- Estado: Implementado y contrastado en vivo (2026-11-28); aceptado el 2026-11-28
- Fase: F3 (corrección)
- Fecha: 2026-11-28

## 1. Objetivo y alcance

Que `ChatMessage::is_self` de Kick diga si el mensaje lo escribió la cuenta que autorizó la sesión de SYON,
y no si coincide con el id del canal configurado. Corrige el pendiente P1 de `docs/estado.md` y el riesgo
anotado en [WT-0.4.2_02](../walkthroughs/WT-0.4.2_02.md).

**Dentro:** obtener de la API de Kick el id del usuario autorizado, pasárselo al conector sin cambiar su
contrato de eventos, reintentos acotados y pruebas.

**Fuera:** cambiar el contrato de `is_self` del dominio, tocar a Twitch (que ya compara con el `user_id` de
`validate`), nuevos permisos de OAuth, dependencias nuevas y el resto de pendientes de F2 y F3.

## 2. Punto de partida

- El conector de Kick lee el feed anónimo de la página (`web.kick.com`) con el id del **canal**
  (`KickChannel::id`, de `settings.toml` o de `kick.com/api/v2/channels`) y arranca antes de que exista la
  sesión: el emisor se registra después, en `Engine::register_kick_sender`.
- `connector::publish` pasa ese id del canal como `self_user_id` al traductor de eventos. Un id de canal no
  tiene por qué ser el id de un usuario, así que `is_self` puede salir mal: si el valor no coincide con el id
  de la cuenta (el `channel_id = 123456` de la prueba del 2026-11-28 parecía de ejemplo), todos los autores,
  incluida la propia cuenta, salen con `Some(false)`.
- Hoy eso queda tapado porque las respuestas del bot se excluyen por la correlación de ecos del
  [diseño 005](005-comandos-filtros-antispam.md), §4. Un mensaje propio escrito a mano en el chat sí se
  trataría como ajeno.
- El permiso `user:read` ya se pide desde el primer inicio de sesión ([ADR-0014](../adr/0014-oauth-de-kick.md)).

## 3. Diseño

**Fuente de la identidad.** `GET https://api.kick.com/public/v1/users`, sin parámetros, devuelve la cuenta del
token; el id está en `data[0].user_id`. Es la cuenta que envía con `POST /chat` (`type: "user"`), así que es la
que hay que reconocer como propia, sea o no la dueña del canal. Los campos del endpoint salen de la
documentación pública de Kick y **están por confirmar en vivo**.

**Dónde vive.**

- `KickApi::current_user_id(token)`: la llamada, con los mismos errores que `channel_broadcaster_id`.
- `OwnUserId` (nuevo, en `syon-platform-kick`): celda compartida y barata de clonar, con `get() ->
  Option<u64>` y `set(u64)`. Los ids de Kick son positivos, así que internamente `0` es «desconocido».
- `KickChannel` lleva un `own_user_id: OwnUserId` (desconocido por defecto). El conector lo lee en **cada**
  publicación en lugar de usar `channel.id`; `channel_id` sirve solo para conectar al feed.
- Una tarea en segundo plano (`identity.rs`) resuelve el id con el `TokenManager` de la sesión restaurada,
  reintenta una vez con `force_refresh` si recibe 401 y escribe el resultado en la celda. Los fallos
  pasajeros (red, 5xx, límite de ritmo) se reintentan con
  [`Backoff`](../../crates/syon-app/src/backoff.rs) hasta 5 intentos; uno sin remedio (un 403, normalmente
  por falta del permiso `user:read`, o un 401 tras renovar) corta al instante. En ambos casos se registra un
  aviso y se deja la identidad desconocida.
- `Engine::start_kick` crea la celda, la entrega al conector dentro de `KickChannel` y a
  `register_kick_sender`, que lanza la tarea solo si hay sesión recuperable.

**Mientras la identidad es desconocida** (antes de resolverse, sin sesión o tras agotar los intentos),
`is_self` es `None` y, por la regla conservadora del diseño 005 §4, esos chats no disparan automatización; el
aviso de «autoría desconocida» ya existe. Sin sesión tampoco hay emisor, así que no se pierde ninguna
respuesta posible. Con sesión, la ventana es de una fracción de segundo tras conectar.

**Alternativas descartadas.**

| Alternativa | Motivo |
|-------------|--------|
| Resolver el id con `block_on` antes de arrancar el conector | Retrasa el arranque y una caída de red momentánea dejaría la identidad sin resolver toda la ejecución |
| Comparar `author_id` en el motor y no en el conector | Cambia el contrato de `is_self` y toca el código de Twitch |
| Usar `channel_broadcaster_id` por `slug` | Es el id del dueño del canal; la cuenta que envía puede ser otra |
| `GET /channels` sin parámetros | Mismo coste, pero devuelve el canal y no la cuenta; `/users` dice lo que se busca |

## 4. Pruebas y criterios de salida

- `current_user_id` contra un servidor local falso: lee `data[0].user_id`, rechaza JSON sin ese campo,
  distingue 401 y errores de red.
- La tarea de identidad: éxito a la primera, éxito tras un 401 con refresco y renuncia tras 5 fallos.
- El conector: un chat cuyo autor es el id de la celda sale con `is_self = Some(true)`, otro con
  `Some(false)`, y antes de `set` con `None`; el id del canal ya no influye.
- `cargo xtask verify` completo sobre un clon limpio. Criterio de salida: con la aplicación real, un mensaje
  propio escrito a mano en el chat de Kick no dispara comandos y uno de otra cuenta sí; lo contrasta el autor.

## 5. Riesgos y pendientes

- Los campos de `GET /users` no se han visto en vivo; si la respuesta difiere, se corrige el lector y este
  diseño.
- Si el usuario inicia sesión con otra cuenta con la aplicación en marcha, la celda conserva el id anterior
  hasta reiniciar. Hoy `syon run` arranca una sola vez, y la interfaz de F9 deberá volver a resolverlo.
- Con la identidad desconocida durante un fallo prolongado, los comandos de Kick no responden; el aviso del
  registro lo deja a la vista.

## 6. Plan de parches propuesto

1. `docs(designs)`: este diseño, su fila en el índice y la fila del frente en `docs/estado.md`.
2. `feat(kick)`: `KickApi::current_user_id`, `OwnUserId` y su lectura en el conector, con pruebas.
3. `feat(kick)`: la tarea de identidad con reintentos y pruebas.
4. `feat(engine)`: el cableado en `start_kick` y `register_kick_sender`; corrige el diseño 005 §3 y §4 y el
   README del crate.
5. `docs(walkthrough)`: cierre y fila del frente a «Hecho».

## 7. Decisiones a aceptar

1. `is_self` de Kick se compara con el id de la cuenta que autorizó la sesión, obtenido de `GET /users`
   con el permiso `user:read` que ya se concede, y deja de depender de `channel_id`.
2. El id viaja en una celda compartida `OwnUserId` que el engine rellena en segundo plano; el conector la
   lee en cada publicación y, mientras esté vacía, `is_self` es `None`.
3. Hasta 5 intentos con espera creciente y un solo refresco de token ante un 401; si no se consigue, aviso
   en el registro y la identidad queda desconocida.
4. Sin dependencias nuevas, sin permisos nuevos y sin cambios en Twitch ni en el dominio.

Aceptado por el autor el 2026-11-28 sin cambios.
