# WT-0.9.0_72: guardar los cambios de una recompensa desde el diálogo

## Contexto

El autor informó de que el precio, el color y otros datos no se actualizaban en Kick ni en Twitch, y de que el
diálogo mostraba la miniatura del vídeo. «Guardar» solo guardaba la asociación: los datos de la recompensa
necesitaban un segundo botón, y al pulsar «Guardar» se perdían.

## Cambios por capa

- `syon-ui`: «Guardar» envía primero la recompensa si cambió y, si la plataforma la acepta, guarda la asociación
  (con el título nuevo) y cierra. Si la rechaza, el diálogo sigue abierto con lo escrito y el motivo. El botón
  aparte queda solo para crear. Se quita la vista previa del medio.
- `syon-ui`, puente y modelos: cada guardado lleva un número y contesta con `RewardSaved`; un fallo ya no
  sustituye la lista de recompensas.
- `syon-platform-kick`: un 403 al editar explica que solo se editan las recompensas creadas desde SYON. El límite
  de Kick sale de documentación de terceros, sin confirmar en vivo.

## Archivos

`crates/syon-ui/src/{views/rewards.rs,bridge.rs,models.rs}`, `crates/syon-platform-kick/src/catalog.rs`,
`assets/i18n/es/rewards.ftl` y `docs/estado.md`.

## Verificación

`cargo fmt --check`, `cargo clippy -p syon-ui -p syon-platform-kick --all-targets -- -D warnings` y
`cargo xtask docs-check`. Las pruebas no se ejecutaron: quedan a cargo del autor.

Firmado: Claude-C · 2026-12-13 · base e6ce0f0 · parches 0001 y 0002 · parcial: faltan pruebas y revisión en vivo (P92)
