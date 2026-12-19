# WT-0.10.1_09: retirada del campo para saltar entre pantallas (P113)

## Contexto

El campo de la barra de título de [WT-0.10.1_08](WT-0.10.1_08.md) se hizo a petición del autor, que después lo descartó
el 2026-12-18: lo ve innecesario porque la barra lateral ya lleva a cada pantalla. Base: `6d0ef71`.

## Cambios por capa

- **`syon-ui` (`shell.rs`, `router.rs`) y `assets/i18n/es/nav.ftl`:** se deshace `6b3a664` entero con `git revert`: sale el
  `Select` de la esquina derecha de la barra superior, el texto `shell-jump` y `Destination::ALL` con su prueba, que solo
  servían al campo. El código vuelve a ser el de antes de P113.
- **`docs/pendientes-hechos.md`:** P113 queda «Cerrado: descartado y retirado», con la historia del campo y de la barra
  inferior que sí se conserva; se arregla de paso el texto de la fila, que había quedado sin punto.
- **`docs/estado.md` y `docs/frentes-hechos.md`:** la fila del frente de WT-0.10.1_08 indica que se retiró, se cierra la
  de esta retirada y pasa a `frentes-hechos.md` la que sobraba de las 10 cerradas.

## Parches

0001 reserva el frente, 0002 revierte el campo y 0003 este cierre.

## Archivos afectados

`crates/syon-ui/src/shell.rs`, `crates/syon-ui/src/router.rs`, `assets/i18n/es/nav.ftl` y `docs/`.

## Verificación

- `cargo fmt --all --check`, `clippy`, `test`, `docs-check`, `arch-check`, `deny` y `machete`: no ejecutados: el entorno de
  este trabajo no tiene la cadena de Rust y las pruebas las ejecuta el autor.
- Comprobado que `shell.rs`, `router.rs` y `nav.ftl` quedan idénticos a como estaban en `d13cb65`, antes del campo.

## Riesgos conocidos

- No compilado: el revert es exacto, pero conviene un `cargo check` por si algún parche posterior tocó esas líneas.

## Firma

Firmado: Claude-C · 2026-12-18 · base 6d0ef71 · concluido
