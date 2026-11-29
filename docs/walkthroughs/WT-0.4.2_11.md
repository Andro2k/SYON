# WT-0.4.2_11: pendientes cortos P17 y P20 (parte)

## Contexto

De los pendientes que dejó la revisión de [WT-0.4.2_09](WT-0.4.2_09.md), los dos más cortos que no dependen del
autor ni de una decisión previa. Base: `origin/master` en `54c732b`. De P20 se hace solo la identidad de Kick; el
resto queda pendiente.

## Cambios

- **P17, `syon-platform-kick/src/connector.rs`:** el `slug` del canal va como un solo segmento de la ruta,
  codificado (`channel_url`), en lugar de interpolarse tal cual. Un `/`, un `?` o un `#` ya no cambian a qué
  dirección se pregunta. No se rechaza ningún nombre que Kick pueda admitir (no se sabe qué caracteres permite);
  solo `.` y `..`, que el cliente HTTP resolvería como parte de la ruta.
- **P20, `syon-platform-kick/src/identity.rs`:** un 403 (normalmente una sesión sin el permiso `user:read`) o un 401
  tras renovar el token cortan al instante en lugar de reintentarse cinco veces, y el aviso pide iniciar sesión de
  nuevo concediendo `user:read`. Los fallos pasajeros siguen reintentándose. Actualizado el diseño 007.

## Parches

- `0001-docs-estado-tomar-P17-y-la-parte-corta-de-P20.patch`
- `0002-fix-kick-codificar-el-slug-del-canal-en-la-direcci-n.patch`
- `0003-fix-kick-no-reintentar-la-identidad-ante-un-fallo-si.patch`
- `0004-docs-walkthrough-cerrar-P17-y-la-parte-corta-de-P20.patch`

## Verificación ejecutada

- Clon limpio de `origin/master` (`54c732b`) con los parches 0001 a 0003 aplicados con `git am` sin `-3` y su propio
  `target`, en Linux: `./validar.sh` en verde con **444 pruebas aprobadas, 0 fallidas** (`clippy -D warnings`,
  `test --workspace --locked`, `docs-check`, `arch-check`, `fmt`, `deny`, `deny` del prototipo y `machete`).
  `cargo-deny` 0.21.0 y `cargo-machete` 0.9.1, no las versiones verificadas (0.22.1 y 0.10.1), que exigen un rustc
  más nuevo que 1.91.1. Con el parche 0004 (solo documentación) se repite `docs-check`.
- Las pruebas nuevas del `slug` comprueban `channel_url` directamente: no hay forma de ejecutar el código anterior
  contra ellas. Las de la identidad (`un_403_no_se_reintenta` y `un_401_tras_renovar_el_token_no_se_reintenta`)
  fallan si el 403 vuelve a tratarse como reintentable, comprobado a mano.

## Pendiente de P20

Siguen abiertos `block_on` en `register_kick_sender` (entraría en pánico dentro de un runtime asíncrono), el
`log::warn!` del bus con el cerrojo de lectura tomado y el id de mensaje de Kick fabricado como `autor@ms`.
