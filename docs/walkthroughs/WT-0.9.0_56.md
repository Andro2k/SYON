# WT-0.9.0_56 — Las cuadrículas de Recompensas y Voz llenan el ancho

## Contexto

Las tarjetas tenían ancho fijo y dejaban un hueco a la derecha. Base: `b1cfd37`.

## Cambios

- `syon-ui/src/views/rewards.rs` y `voice.rs`: el ancho pasa a ser el mínimo y las tarjetas crecen (`flex_1`).
- `syon-ui/src/views/mod.rs`: `grid_fillers` evita que las tarjetas de la última fila se estiren de más.

## Verificación

Solo `cargo fmt --all --check`. Sin compilar ni probar: a cargo del autor.
