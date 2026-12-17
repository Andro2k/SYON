# WT-0.9.0_104 · Barra de herramientas del Registro

Agente: Claude-C

## Contexto
La barra mezclaba botones de texto y desplegables sin icono, y no había forma de ir a un día concreto.

## Cambios por capa
- `syon-ui`: un selector de fecha filtra las ejecuciones por día de arranque; seguir, copiar y abrir
  carpeta pasan a ser iconos con su descripción; los tres desplegables y sus opciones llevan icono.
- `assets/i18n`: `logs-date` y `logs-no-runs-day`.

## Verificación
`cargo fmt --check` y `cargo clippy -p syon-ui --all-targets -- -D warnings`. Las pruebas y la revisión
visual quedan a cargo del autor.
