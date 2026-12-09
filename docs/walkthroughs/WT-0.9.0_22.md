# WT-0.9.0_22: barra de estado arriba, sin encabezado y tabla de comandos

## Contexto

El autor pidió tres cosas sobre una captura de la pantalla de Comandos (P84): quitar de todas las pantallas el
encabezado con título y subtítulo, sustituir la lista de comandos por un `DataTable` con un `PopupMenu` en la última
columna, y reunir la parte de arriba en un solo `StatusBar` con el botón de la barra lateral.

## Cambios por capa

Solo `syon-ui` y los textos:

- **`shell.rs`**: nueva barra `StatusBar` a todo el ancho, bajo la barra de título, con el botón de plegar, un divisor y
  la miga de pan (la que antes estaba dentro del marco). Se quitan `page_title` y la cabecera de la barra lateral (el
  icono genérico y «SYON»). El contenido lleva 12 px de margen superior para que no pegue con el borde del marco.
- **`router.rs` y `assets/i18n/es/nav.ftl`**: se quita `Destination::blurb` y los `blurb-*`, que solo servían al subtítulo.
- **`views/commands.rs`**: la lista de tarjetas pasa a `DataTable`. Columnas: Comando, Respuesta, Rol, Activo (el
  interruptor) y, fija a la derecha, el botón de tres puntos que abre un `PopupMenu` con «Editar» y «Borrar» (en rojo).
  Los botones «Nuevo comando» y «Reglas generales» siguen encima de la tabla. La tabla recibe la lista nueva cuando
  cambian los ajustes. Textos nuevos en `commands.ftl`.
- README de `syon-ui` y la línea de la estructura de la ventana del diseño 016.

## Decisiones que tomé

- La miga de pan se queda, ahora dentro de la barra de estado: sin el título grande es lo único que dice en qué pantalla
  estás.
- Los botones de acción de Comandos no van en la barra, sino sobre la tabla.
- La tabla no permite mover ni ordenar columnas; no hay datos que ordenar todavía.
- Con las «Reglas generales» abiertas la página se desplaza y la tabla no baja de 240 px.

## Verificación

- `cargo fmt --all --check` y `cargo xtask docs-check`.
- No ejecutado, lo ejecuta el autor: compilación, `clippy -D warnings`, pruebas y verlo en pantalla. Las API de
  `DataTable`, `PopupMenu` y `StatusBar` se comprobaron leyendo `gpui-component 0.12.0`, no compilando.

## Riesgos conocidos

- El borde de la barra de estado se invierte (abajo en vez de arriba) con `border_t_0` y `border_b_1`; mirar que se vea.
- Un clic en el interruptor también selecciona la fila.
- El botón de opciones va envuelto en `pressable`; si el menú no abre, probar sin el envoltorio.

## Firma

Firmado: Claude-B · 2026-12-09 · base 2de1b15 · parches 0001 a 0003 · concluido
