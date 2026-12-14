# WT-0.9.0_80: la interfaz se adapta al ancho de la ventana

## Contexto

El autor mostró un reproductor como referencia: barra lateral que se abre sola cuando hay sitio y márgenes a los
lados con la ventana maximizada.

## Cambios

- `shell.rs`: la barra lateral se abre desde 1280 px y se pliega por debajo. El botón manda hasta que la ventana
  vuelve a cruzar ese umbral.
- `shell.rs`: la página mide como mucho 1440 px y queda centrada. Chat y Ajustes siguen a todo el ancho porque
  reparten ellos sus paneles.
- `views/music.rs`: el ancho mínimo de las recientes baja a 96 px para que sigan cabiendo tres en su columna.

El desplazamiento de cada pantalla vive dentro de la columna centrada: la rueda no actúa sobre los márgenes.

## Verificación

`cargo fmt --check`, `cargo clippy -p syon-ui --all-targets -- -D warnings` y `cargo xtask docs-check`. La prueba
de la barra compila pero no se ejecutó, y no se abrió la interfaz.

Firmado: Claude-C · 2026-12-14 · base 6ee0f41 · parche 0001 · parcial: falta verlo en la app (P105)
