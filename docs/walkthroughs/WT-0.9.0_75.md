# WT-0.9.0_75: ajustes de la pantalla de Música

## Contexto

Tras probar WT-0.9.0_74, el autor vio que no salían los iconos de la cola y pidió las recientes en 2 × 3 al lado
de lo que suena, ese widget nivelado y las playlists en un diálogo.

## Cambios

- `assets.rs`: se incrustan `ListPlus` y `Trash`, que faltaban en la lista.
- Disposición de partida: lo que suena y pedir ocupan 5 columnas; las recientes pasan a su derecha.
- Recientes: seis pistas en dos filas de tres.
- Lo que suena: la carátula mide lo mismo de alto que los datos y los controles.
- Playlists: pulsar una portada abre un diálogo (`views/playlist.rs`); si se borra la playlist, se cierra.

## Verificación

`cargo fmt --check`, `cargo clippy -p syon-ui --all-targets -- -D warnings` y `cargo xtask docs-check`. No se abrió
la interfaz ni se ejecutaron pruebas.

Firmado: Claude-C · 2026-12-13 · base 5a04337 · parches 0001 y 0002 · parcial: falta revisarlo en la app (P101)
