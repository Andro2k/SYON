# WT-0.4.2_16: comprobación de los ids de Kick (P22)

## Contexto

Cierra P22. Con `channel_id` y `chatroom_id` en los ajustes, el conector de Kick no preguntaba nunca por el
canal, así que un id equivocado no daba error: el chat o los eventos del canal no llegaban, que es lo que pasó
en el contraste del 2026-11-29 ([WT-0.4.2_13](WT-0.4.2_13.md)). Base: `origin/master` en `4a58bb9`.

## Cambios

- **`syon-platform-kick/src/connector.rs`:** antes de la primera sesión, `run` llama a `verify_known_ids`. Si
  los ajustes dan los dos ids, pregunta una vez a Kick por el canal con un plazo de 5 s y, si no coinciden,
  escribe un `log::warn!` que dice qué id es cuál (`channel_id es 1 y Kick da 7`) y que revise `[kick]` en
  `settings.toml`. **No corrige los ids**: la conexión sigue con los indicados. Si Kick bloquea la consulta
  (403) o no contesta a tiempo, se anota en depuración y no cambia nada, que es para lo que existían los ids.
  El texto del aviso sale de `id_mismatch`, una función pura.
- **Documentación:** [ADR-0015](../adr/0015-conexion-al-feed-de-kick.md) (antes decía que con ids no se
  consulta), el README del crate, el comentario de `KickSettings::channel_id` y el ejemplo del
  [diseño 003](../designs/003-arranque-de-plataformas-y-binario.md).

## Parches

- `0001-docs-estado-anotar-el-frente-de-la-comprobaci-n-de-i.patch`
- `0002-feat-kick-avisar-si-los-ids-de-los-ajustes-no-coinci.patch`
- `0003-docs-walkthrough-cerrar-P22-la-comprobaci-n-de-ids-d.patch`

## Verificación ejecutada

- Linux, Rust 1.91.1, sobre `origin/master` (`4a58bb9`) con los parches aplicados: `fmt --check`,
  `clippy --all-targets -D warnings`, `test --workspace --locked` con **449 pruebas aprobadas, 0 fallidas**,
  `xtask docs-check`, `xtask arch-check`, `cargo deny check` y `cargo machete`, todos sin problemas.
  `syon-tts-rodio` quedó fuera de `clippy` y de las pruebas porque necesita las librerías de audio del sistema.
- Las dos pruebas de conexión se hicieron fallar a propósito sin la comprobación. La del 403 comprueba que la
  conexión sigue adelante con los ids dados; la de ids que no coinciden, que suscribe al chat de los ajustes
  (`chatrooms.2.v2`) y no al de Kick. La tercera prueba fija el texto del aviso para cada id.
- La prueba antigua `con_los_ids_indicados_no_consulta_el_canal` se sustituyó: ya no es cierto que no se
  consulte.

## Límites

- El aviso no se probó como línea del registro, solo su texto. Probar el `log::warn!` exigiría instalar un
  registrador global en las pruebas del crate.
- Un arranque con ids indicados hace ahora una petición más. Si Kick la deja colgada, el arranque espera hasta
  5 s antes de la primera sesión; si la bloquea con un 403, vuelve al instante.
- No se probó contra Kick real: que el aviso salga con un id equivocado de verdad lo confirma el autor, por
  ejemplo poniendo un `channel_id` de más en `settings.toml` y mirando `~/.SYON/data/syon.log`.
