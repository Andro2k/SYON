# WT-0.9.0_103 · Paneles que se adaptan y reproductor completo en el Panel

Agente: Claude-C

## Contexto
Al reducir un panel, el contenido del resumen salía cortado, y el reproductor del Panel no tenía el
aspecto ni el volumen de «Sonando ahora».

## Cambios por capa
- `syon-ui`: cada panel mide su hueco y ajusta resumen, cuentas, plataformas y reproductor.
- El reproductor muestra carátula a todo el alto, quién pidió la pista, tiempos y volumen; oculta
  detalles cuando no caben.

## Verificación
`cargo fmt --check` y `cargo clippy -p syon-ui --all-targets -- -D warnings`. Las pruebas y la revisión
visual quedan a cargo del autor.
