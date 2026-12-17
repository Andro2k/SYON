# WT-0.10.0_10: estilo, color y manual de comandos de los widgets

## Contexto

El autor pidió controles en el panel de widgets para el estilo y el color que enseñaban las vistas previas, y un manual de
cada widget con sus comandos.

## Cambios por capa

- Aplicación (`syon-app`): `OverlayWidgetStyle` (color sólido u oscuro), `OverlayAccent` (paleta fija de siete colores o el
  del tema) y los campos `widget_style` y `accent` de la apariencia; el evento `WidgetLook`.
- Adaptadores: `[overlay.appearance]` guarda `widget_style` y `accent` (un archivo sin ellos carga con sus valores por
  defecto); el servidor envía el estilo y el color a los widgets al conectarse y al cambiar, y las páginas aplican
  `data-wstyle` y `--accent` (con texto claro u oscuro según la luminosidad). `?style=` en la dirección sigue mandando.
- Motor: publica el estilo y el color al arrancar y al guardar `[overlay]`.
- Interfaz: botones de estilo y de color en el detalle de cada widget, que guardan al momento, y una sección «Manual» con los
  comandos de chat (con el prefijo y los nombres guardados), los parámetros de la dirección y una nota para los widgets sin
  comandos (reloj, encuesta, mensaje fijado y explosión).

## Parches

0001 reserva, 0002 estilo y color en vivo, 0003 panel y manual, 0004 este walkthrough.

## Archivos afectados

`crates/syon-{app,storage-toml,engine,overlay-http,ui}`, `assets/i18n/es/widgets.ftl`, `docs/`.

## Verificación

- `rustfmt` sobre los archivos de Rust tocados: correcto.
- `cargo clippy`, `cargo test`, `docs-check`, `arch-check`, `cargo xtask verify` y OBS: no ejecutado: lo ejecuta el autor.

## Riesgos conocidos

- El color es de una paleta fija; un color libre en hexadecimal queda para otro día.
- Los widgets de píxeles (marcador y muertes) no usan el color de acento: su paleta es propia.
- El reloj sigue tomando `hours` y `seconds` de la dirección: no tienen control en el panel.

## Firma

Firmado: Claude-D · 2026-12-17 · base 3c4a05c · parches 0001 a 0004 · parcial: sin compilar ni probar; lo ejecuta el autor
