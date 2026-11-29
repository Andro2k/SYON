# WT-0.4.2_13: seguidores de Kick y contraste en vivo del 2026-11-29

## Contexto

El autor probó en Windows los seguidores en las dos plataformas (P7) y los permisos del archivo de credenciales
(P8). Resultado:

- **Twitch:** el seguidor llegó (`empezó a seguir el canal`).
- **Kick:** con `channel_id = 123456` no llegó nada. Ese valor era de ejemplo, y la primera corrección del autor
  puso el `user_id` (el id de usuario) en lugar del `id` del canal. Con el `id` correcto, el feed del canal
  empezó a entregar eventos, `GoalProgressUpdateEvent` entre ellos, pero el seguidor no salió como
  `FollowersUpdated` ni como línea `kick seguidores: N`. Las tres cifras de Kick son distintas: el `id` del canal,
  el `user_id` y `chatroom.id`; el canal y el usuario no coinciden, lo que confirma el motivo del diseño 007.
- **Permisos:** `icacls` mostró en `credentials.toml` el grupo `CodexSandboxUsers` con lectura heredada, además de
  `SYSTEM`, `Administradores` y el usuario. El autor restringió la carpeta de datos a su usuario y el archivo
  quedó solo con él. SYON solo fija permisos en Unix (`0600`); en Windows confía en la herencia.

## Cambios

- `syon-platform-kick`: el traductor registra en nivel debug la forma de lo que no traduce (`evento sin traducir`):
  nombres de campos, números, booleanos y nulos, con cada texto sustituido por su longitud, acotada a 5 niveles
  y 800 caracteres. No recibe nombres de usuario ni mensajes. Sirve para modelar el seguidor de Kick (P23).
- `README.md`: nueva sección «Ajustes de Kick» que dice qué campo de la respuesta de Kick es `channel_id` y cuál
  `chatroom_id`, y que un `channel_id` equivocado no da error.
- `docs/estado.md`: P8 a «Hecho», P7 acotado, y pendientes nuevos P21 (que SYON fije los permisos en Windows),
  P22 (comprobar los ids de Kick), P23 (modelar el seguidor de Kick) y P24 (qué hacer con los eventos no
  modelados).

## Parches

- `0001-docs-estado-anotar-el-frente-de-seguidores-de-Kick-y.patch`
- `0002-feat-kick-registrar-en-debug-la-forma-de-los-eventos.patch`
- `0003-docs-registrar-el-contraste-del-2026-11-29-y-documen.patch`
- `0004-docs-walkthrough-cerrar-los-seguidores-de-Kick-y-el-.patch`

## Archivos afectados

- `crates/syon-platform-kick/src/events.rs`
- `README.md`, `docs/estado.md` y este walkthrough

## Verificación

- Dos pruebas nuevas: la forma conserva campos y números pero no textos, y se acota en profundidad y tamaño.
- `./validar.sh` más `cargo deny` y `cargo machete` sobre un clon limpio de `origin/master` con los parches
  aplicados con `git am` sin `-3` y su propio `target`. Solo en Linux.
- Lo contrastado en vivo sale de la salida de terminal del autor en Windows.

## Riesgos conocidos

- **Hipótesis sin confirmar:** que el seguidor de Kick llegue como `GoalProgressUpdateEvent` se deduce de las
  horas (llegaron al seguir y dejar de seguir con la cuenta de prueba). Hasta ver su forma con
  `SYON_LOG=debug` no se sabe si trae el número de seguidores, la meta u otra cosa.
- El registro de la forma solo cubre eventos que el traductor no entiende; un evento conocido al que le falta un
  campo obligatorio también cae ahí.
- Con un `channel_id` equivocado SYON no avisa (P22).
