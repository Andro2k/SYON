# WT-0.9.0_107 · Días y tamaño del registro configurables

Agente: Claude-C

## Contexto
Solo se guardaban las 5 últimas ejecuciones, así que un registro del día anterior podía haberse perdido
al pedir un informe.

## Cambios por capa
- `syon-app` y `syon-storage-toml`: `[logging]` gana `keep_days` (7) y `max_size_mb` (32).
- `syon-engine`: la poda es por fecha de arranque y cada archivo ocupa como mucho la mitad del tope.
- `syon-ui` y `assets/i18n`: grupo «Registro» en Ajustes > General.
- `docs/adr/0006`: recoge la retención nueva.

Se aplica al reiniciar SYON.

## Verificación
`cargo fmt --check` y `cargo clippy --all-targets -- -D warnings` en los cuatro crates tocados. Las
pruebas, también las nuevas de poda por fecha, quedan a cargo del autor.
