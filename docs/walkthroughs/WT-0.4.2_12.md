# WT-0.4.2_12: menores restantes de P20

## Contexto

Cierra P20, la lista de menores que dejó la revisión de [WT-0.4.2_09](WT-0.4.2_09.md). La parte de la identidad
de Kick se hizo en [WT-0.4.2_11](WT-0.4.2_11.md); aquí van los otros tres. Base: `origin/master` en `6289388`.

## Cambios

- **`syon-engine/src/engine.rs`:** `start_platforms` (la sesión de Kick y la de Twitch) y `login` bloqueaban con
  `block_on`, que entra en pánico si quien llama ya está dentro de un runtime. Pasan por `block_outside_runtime`,
  que en ese caso devuelve un error que dice qué hacer: Kick arranca sin emisor ni identidad, Twitch no arranca y
  `login` falla, con el motivo en el resultado y en el registro. La documentación de `start_platforms` dice ahora
  que bloquea. Prueba: `tests/engine_blocking_context.rs`.
- **`syon-engine/src/{subscriber,event_bus}.rs`:** `Subscriber::deliver` escribía el `log::warn!` de saturación con
  el cerrojo de lectura de la lista de consumidores tomado. Ahora devuelve el aviso pendiente
  (`Delivery::Dropped { warn }`) y `publish` lo escribe tras soltar el cerrojo. Pruebas: una unitaria sobre
  `deliver` y `tests/bus_warning_outside_lock.rs`.
- **`syon-platform-kick/src/events.rs` y README:** un chat sin id recibía `autor@ms`, y dos mensajes del mismo
  autor en el mismo milisegundo compartían id; el engine descarta como duplicado un mensaje con el mismo id de
  plataforma. Se añade un contador del proceso (`autor@ms#n`). El feed real manda el id, así que es un caso de
  reserva.

## Parches

- `0001-docs-estado-anotar-el-frente-de-los-menores-restante.patch`
- `0002-fix-engine-no-entrar-en-p-nico-al-bloquear-dentro-de.patch`
- `0003-fix-engine-escribir-el-aviso-de-saturaci-n-fuera-del.patch`
- `0004-fix-kick-hacer-nico-el-id-fabricado-de-un-chat-sin-i.patch`
- `0005-docs-walkthrough-cerrar-los-menores-restantes-de-P20.patch`

## Verificación ejecutada

- Clon limpio de `origin/master` (`6289388`) con los parches 0001 a 0004 aplicados con `git am` sin `-3` y su propio
  `target`, en Linux: `./validar.sh` en verde con **448 pruebas aprobadas, 0 fallidas** (`clippy -D warnings`,
  `test --workspace --locked`, `docs-check`, `arch-check`, `fmt`, `deny`, `deny` del prototipo y `machete`).
  `cargo-deny` 0.21.0 y `cargo-machete` 0.9.1, no las versiones verificadas (0.22.1 y 0.10.1), que exigen un rustc
  más nuevo que 1.91.1. Con el parche 0005 (solo documentación) se repite `docs-check`.
- Cada prueba nueva se hizo fallar a propósito sin su arreglo: la del engine reproduce el pánico de Tokio
  («Cannot start a runtime from within a runtime»), la del bus se bloquea y vence su plazo de 5 s, y la del id
  fabricado falla con un contador fijo. La prueba unitaria de `deliver` cubre el nuevo contrato.

## Límites

- La prueba del engine cubre `login` de Kick y de Twitch. `register_kick_sender` usa el mismo auxiliar, pero no se
  prueba directamente: haría falta arrancar el conector de Kick contra la red.
- Un uso dentro de un runtime sigue sin funcionar (devuelve un error): el engine es una API síncrona por diseño.
  Hacerla asíncrona no entra aquí.
