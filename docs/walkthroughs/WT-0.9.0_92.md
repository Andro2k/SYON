# WT-0.9.0_92: widgets de datos (encuesta, marcador, muertes y chatters)

## Contexto

Segundo grupo del [diseño 025](../designs/025-widgets-de-datos.md), pedido por el autor con dos imágenes de referencia.

## Cambios por capa

- Adaptador (`syon-overlay-http`): tarjeta formal `fcard` y cajas `px` en `base.css`; funciones de pixel art en
  `common.js`; encuesta y chatters con la tarjeta formal (`?style=dark` la pone negra); marcador y muertes con caja de
  pixel art, icono de trofeo o calavera y cifras de cuadrados SVG que rebotan al cambiar.
- Documentos: diseño 025 y estado.

## Parches

0001 reserva, 0002 diseño, 0003 widgets, 0004 este walkthrough.

## Archivos afectados

`crates/syon-overlay-http/src/pages.rs`, `pages/{base.css,common.js}`, `pages/widgets/{poll,score,deaths,chatters}.html`, `docs/`.

## Verificación

- `rustfmt --check` sobre `pages.rs`: correcto.
- Compilación, clippy, pruebas, `docs-check`, `arch-check`, `cargo xtask verify` y OBS: no ejecutado: lo ejecuta el autor.

## Riesgos conocidos

- Los chatters ya no pintan el nombre con su color ni dibujan fotos: muestran la inicial.
- Las cifras del marcador y de las muertes son siempre blancas; los textos usan la fuente monoespaciada del sistema.
- Sin ver en OBS.

## Firma

Firmado: Claude-D · 2026-12-15 · base b90e529 · parches 0001 a 0004 · sin verificar; faltan mensaje fijado, shoutout y emotes
