# WT-0.9.0_85: rediseño del overlay de música (primera parte)

## Contexto

Primer parche del [diseño 023](../designs/023-overlay-de-musica.md), pedido por el autor.

## Cambios por capa

- Adaptador (`syon-overlay-http`): música con fondo de portada desenfocada, cuatro tamaños (`?layout=`),
  estado de reproducción y modo `?demo=1`.
- Interfaz: botón para copiar la dirección del overlay en Música y en cada tarjeta de Widgets.
- Corrección tras verla en OBS: el cuadrado ya no corta el título, se recortan las franjas negras de las miniaturas de YouTube y `?pos=` elige la esquina (por defecto arriba a la izquierda).
- Documentos: diseño 023 y estado.

## Parches

0001 reserva, 0002 diseño, 0003 página, 0004 este walkthrough, 0005 botones de copiar.

## Archivos afectados

`crates/syon-overlay-http/src/pages.rs`, `pages/music.{html,css,js}`, `syon-ui/src/views/{music,widgets}.rs`, `assets/i18n/es/music.ftl`, `docs/`.

## Verificación

- `rustfmt --check` sobre `pages.rs`: correcto.
- Compilación, clippy, pruebas, `docs-check`, `arch-check`, `cargo xtask verify` y OBS: no ejecutado: lo ejecuta el autor.

## Riesgos conocidos

El tamaño aún no se elige desde la aplicación (parche 2 del diseño 023). Sin ver en OBS.

## Firma

Firmado: Claude-D · 2026-12-15 · base 34f71eb · parches 0001 a 0004 · sin verificar; falta el selector de tamaño en la app
