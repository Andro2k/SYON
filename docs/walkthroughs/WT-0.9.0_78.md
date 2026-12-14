# WT-0.9.0_78: reparto de tarjetas y alineación de roles

## Contexto

El autor pidió que Widgets y las recientes de Música repartan el ancho como Recompensas, y que se alineen las
etiquetas de rol de Comandos.

## Cambios

- `views/widgets.rs`: las tarjetas de «Todos los widgets» crecen hasta llenar la fila, con `grid_fillers` para que
  la última no se estire. Las sugerencias siguen siendo un carrusel.
- `views/music.rs`: las recientes ya no están limitadas a tres por fila; caben las que dé el ancho.
- `views/commands.rs`: las celdas de rol y plataforma ocupan el alto de la fila y centran su contenido.

## Verificación

`cargo fmt --check`, `cargo clippy -p syon-ui --all-targets -- -D warnings` y `cargo xtask docs-check`. No se abrió
la interfaz ni se ejecutaron pruebas.

Firmado: Claude-C · 2026-12-14 · base 0aac86a · parches 0001 a 0003 · parcial: falta verlo en la app (P103)
