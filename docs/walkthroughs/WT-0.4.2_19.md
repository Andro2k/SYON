# WT-0.4.2_19: registro de lo contrastado en vivo el 2026-11-29

## Contexto

El autor ejecutó `syon login kick`, `syon login twitch` y `syon` con `SYON_LOG=debug`, y confirmó dos
pendientes. Este paso lo deja anotado para que el estado no dependa de la conversación. Solo toca
documentación. Base: `origin/master` en `43fc91f`.

## Qué se vio y qué se confirmó

- **Inicio de sesión desde cero** (P7, parte): en Kick con el callback `8080` y en Twitch con el `8081`, la
  sesión quedó guardada en las dos. Después `syon` arrancó con las dos escuchando, y llegaron el chat y los
  canjes de recompensas de ambas.
- **Eventos de Kick sin modelar:** la consola mostró `ChatroomClearEvent`, `PollUpdateEvent` (dos veces
  seguidas) y `PollDeleteEvent` como «evento desconocido». Es el dato que esperaba P24.
- **ADR-0019 aceptado** por el autor tal como está (P9).
- **P19 confirmado** por el autor. El mensaje no dio el detalle de la prueba, así que la fila solo dice que lo
  confirmó.
- **Sin ver todavía:** suscripciones, regalos y raids.

## Cambios

- **`docs/estado.md`:** P7 queda solo con los eventos que faltan; P9 y P19 pasan a «Hecho»; P24 anota los tres
  eventos vistos; la fila de contraste, el párrafo de F2 y los bullets de «Pendiente de decidir o verificar»
  (contraste, OAuth, feed de Kick y ADR-0019) reflejan lo anterior.
- **`docs/adr/0019-guardado-con-esquema-mas-nuevo.md` y su índice:** de «Propuesta» a «Aceptada el 2026-11-29».
- **`docs/requirements/paridad.md`:** las filas de Kick y Twitch dejan de pedir el inicio de sesión desde cero.

## Parches

- `0001-docs-estado-anotar-el-frente-del-registro-del-contra.patch`
- `0002-docs-registrar-el-inicio-de-sesi-n-desde-cero-el-ADR.patch`
- `0003-docs-walkthrough-cerrar-el-registro-del-contraste-en.patch`

## Verificación ejecutada

- `xtask docs-check` en cada commit del conjunto y `fmt --check`. Es solo documentación: no se tocó código y
  la validación completa de [WT-0.4.2_17](WT-0.4.2_17.md) sigue valiendo para el código.

## Límites

- Todo lo contrastado en vivo sale de lo que el autor pegó; no se pudo comprobar aquí, sin cuentas de Kick ni
  de Twitch.
