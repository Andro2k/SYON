# WT-0.4.2_22: aviso de Kick sin credenciales de la aplicación (P25)

## Contexto

Cierra P25. Una compilación de desarrollo sin `.env` no incluye las credenciales de la aplicación. Twitch lo
decía («no arrancó: faltan credenciales»), pero Kick se conectaba al chat de forma anónima, sin emisor ni
identidad propia, y sus comandos no respondían, sin ninguna señal ni en la consola ni en el registro
(registro del 2026-11-29). Base: `origin/master` en `d4eb594`.

## Decisión

Kick **sigue arrancando** sin credenciales, porque el [diseño 003](../designs/003-arranque-de-plataformas-y-binario.md)
fija que recibe eventos sin ellas. Lo que cambia es que ahora lo dice. Se descartó hacer que no arranque
como Twitch: dejaría al autor sin ver el chat ni los eventos en una compilación sin `.env`, que es lo útil
para depurar.

## Cambios por capa

- **`syon-engine`:** `PlatformStart` lleva `warnings: Vec<PlatformStartWarning>`, con una variante,
  `AnonymousWithoutCredentials`. `start_platforms` la añade cuando Kick arranca y `credentials.kick` es
  `None`; `report` la registra con `log::warn!` (`engine: Kick arrancó con una limitación: …`). Sin aviso si
  hay credenciales o si Kick ya estaba en marcha. Twitch no cambia: sin credenciales sigue sin arrancar.
- **`syon` (binario):** tras «Kick: escuchando», `run` imprime por `stderr` cada aviso con
  `warning_line`, una función pura que añade el detalle de las variables de entorno que faltan, que solo
  conoce el binario (el engine no sabe de variables de entorno).
- **Documentación:** la firma de `start_platforms` en el diseño 003 (sección 5) y el comentario del método.

## Parches

- `0001-docs-estado-tomar-P25-y-P5-y-anotar-el-frente.patch`
- `0002-feat-engine-avisar-cuando-Kick-arranca-sin-las-crede.patch`
- `0003-feat-syon-imprimir-el-aviso-cuando-Kick-arranca-sin-.patch`
- `0004-docs-design-proponer-el-dise-o-008-de-recompensas-F5.patch` y `0005` (cierre), que son de P5 y de
  este walkthrough.

## Archivos afectados

`crates/syon-engine/src/{platforms,engine,lib}.rs`, `crates/syon-engine/tests/{engine_platforms,engine_chat}.rs`,
`crates/syon/src/commands.rs`, `docs/designs/003-arranque-de-plataformas-y-binario.md` y `docs/estado.md`.

## Verificación ejecutada

- Linux, Rust 1.91.1, en un clon limpio de `origin/master` (`d4eb594`) con los parches 0001 a 0003 aplicados
  con `git am` sin `-3` y su propio `target`: `./validar.sh` con `fmt --check`, `clippy --all-targets -D warnings`,
  `test --workspace --locked` con **466 pruebas aprobadas, 0 fallidas**, `xtask docs-check`,
  `xtask arch-check`, `cargo deny` (workspace y prototipo, 0.22.2) y `cargo machete` (0.10.1), todos en verde.
  Los parches 0004 y 0005 solo tocan documentación; se repitió `docs-check` con los cinco aplicados.
- Las pruebas se escribieron antes que el código y fallaron al compilar sin el campo `warnings`. La de
  `engine_platforms.rs` comprueba el aviso sin credenciales y que no hay aviso al arrancar de nuevo
  (`AlreadyRunning`); la de `engine_chat.rs`, que con credenciales no hay aviso. En el binario, dos pruebas
  fijan `warning_line` con y sin el detalle de las variables.

## Límites

- No se ejecutó el binario contra Kick real: que la línea salga en una consola sin `.env` lo confirma el autor
  con `syon run` y `[kick] enabled = true`.
- El aviso solo cubre la falta de credenciales. Con credenciales pero sin sesión guardada, Kick sigue
  respondiendo `NotLoggedIn` al enviar, que ya era el comportamiento.
- No se probó la CI de Windows.

## Firma

Firmado: Claude-D · 2026-11-29 · base d4eb594 · parches 0001 a 0005 · concluido
