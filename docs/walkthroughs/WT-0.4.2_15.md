# WT-0.4.2_15: el seguidor de Kick (P23) y las filas desfasadas del estado

## Contexto

El registro de depuración del autor (`SYON_LOG=debug`, Windows, 2026-11-29) mostró la forma de lo que Kick manda
al seguir el canal: un `GoalProgressUpdateEvent` con `type` (texto de 9 caracteres), `status` (texto de 6),
`count_from_creation: true`, `current_value` (237, luego 238), `target_value: 300` y varios ids y fechas. El valor
subió de 237 a 238 al seguir el canal, y coincide con el total de seguidores que Kick daba por la API pública
(238). Es decir, el total de seguidores llega como progreso de una meta de seguidores, no como `FollowersUpdated`.

Además, seis filas de la tabla de frentes decían «falta que el autor aplique los parches» con los parches ya
aplicados, por una regla de la propia tabla.

## Cambios

- `syon-platform-kick`: `GoalProgressUpdateEvent` se traduce como `FollowersUpdated { count: current_value }`
  solo si `type` es `followers` y `count_from_creation` es `true`. Una meta de otro tipo, o que no cuente desde la
  creación, o con datos incompletos o de otro tipo, queda sin traducir, y el tipo de una meta ajena se anota en
  el registro de depuración. Dos pruebas nuevas.
- `README.md` del crate y sección 8 del diseño 002: recogen cómo llega el total de seguidores y que la igualdad
  `type == followers` está por confirmar.
- `docs/estado.md`: se quita la frase «falta que el autor aplique los parches» de las seis filas y se corrige la
  regla de la tabla, que pedía anotar el hash del parche aplicado.

## Parches

- `0001-docs-estado-tomar-P23-y-anotar-el-frente-del-seguido.patch`
- `0002-feat-kick-dar-el-total-de-seguidores-a-partir-de-la-.patch`
- `0003-docs-estado-quitar-falta-que-el-autor-aplique-los-pa.patch`
- `0004-docs-walkthrough-cerrar-P23-el-seguidor-de-Kick.patch`

## Archivos afectados

- `crates/syon-platform-kick/src/events.rs` y `README.md`
- `docs/designs/002-plataformas-kick-twitch.md`
- `docs/estado.md` y este walkthrough

## Verificación

- Pruebas nuevas: una meta de seguidores desde la creación da el total (también con `Followers` en mayúscula) y
  seis casos de meta no traducida (otro tipo, sin contar desde la creación, sin ese campo, sin valor actual,
  valor de otro tipo y sin tipo).
- `./validar.sh` más `cargo deny` y `cargo machete` sobre un clon limpio de `origin/master` con los parches
  aplicados con `git am` sin `-3` y su propio `target`. Solo en Linux.
- **Confirmado en vivo por el autor el 2026-11-29**, con el código aplicado y compilado: al dejar de seguir y volver a
  seguir con la cuenta de prueba salió `kick seguidores: 237` y `kick seguidores: 238`, y el registro no mostró ninguna
  línea «meta de otro tipo sin traducir», así que el tipo de la meta es `followers`. (La primera prueba, con el binario
  anterior, seguía mostrando «evento desconocido».)

## Riesgos conocidos

- Cada progreso de la meta produce una línea `kick seguidores: N`, aunque el total no cambie (por ejemplo, si se
  edita la meta). No se filtran los repetidos.
- Solo da el total de seguidores, no quién siguió: Kick no entrega el nombre en este feed.
- Las metas de suscriptores u otro tipo siguen sin traducirse.
