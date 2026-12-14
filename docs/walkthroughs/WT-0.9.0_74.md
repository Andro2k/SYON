# WT-0.9.0_74: cola arrastrable y playlists en mosaico

## Contexto

El autor pidió mover la cola arrastrando, quitar o guardar cada pista desde su fila, y ver las playlists como
cuadrados que despliegan su lista. Además no podía crear playlists: la rejilla de widgets toma el foco con
cualquier clic dentro de un widget y se lo quitaba al campo de texto.

## Cambios por capa

- `syon-app`: `MusicQueue::remove_at` y `move_entry`, que comprueban el id por si la cola ya avanzó.
- `syon-engine`: quitar, mover y añadir a una playlist una pista conocida.
- `syon-ui`: el cuerpo de cada widget para el clic antes de que llegue a la rejilla (vale para todas las
  pantallas; el widget se selecciona por su cabecera). Cola con arrastre y dos botones por fila. Playlists con
  portada de cuatro carátulas; pulsar abre o cierra la lista, con carátula y botón de quitar.

## Archivos

`crates/syon-app/src/music.rs`, `crates/syon-engine/src/music.rs`,
`crates/syon-ui/src/{bridge.rs,models.rs,views/music.rs,views/panel.rs}`, `assets/i18n/es/music.ftl` y
`docs/estado.md`.

## Verificación

`cargo fmt --check`, `cargo clippy -p syon-ui -p syon-engine -p syon-app --all-targets -- -D warnings`, la prueba
`mover_y_quitar` de `syon-app` y `cargo xtask docs-check`. No se abrió la interfaz: la causa del foco sale de leer
el código de la rejilla. El resto de las pruebas queda a cargo del autor.

Firmado: Claude-C · 2026-12-13 · base e9e3743 · parches 0001 a 0003 · parcial: falta probarlo en la app (P101)
