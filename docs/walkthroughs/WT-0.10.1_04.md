# WT-0.10.1_04: detalle de cada widget ordenado en secciones y tarjetas

## Contexto

El autor mostró capturas de los widgets (shoutout, encuesta, combo y marcador) con los controles «acumulados»: el
formulario era una sola pila de campos, apariencia, estilo, dirección para OBS y manual, y en el manual el texto de ayuda
se salía del recuadro y se pisaba con la vista previa. Base: `978523f`.

## Causa

- `WidgetDetail::form` metía todo en una columna fija de 380 px, con los bloques separados solo por un hueco.
- En `manual_view` cada línea era una fila con el comando en 210 px fijos y la ayuda con `flex_1` sin ancho mínimo, así que
  en 380 px la ayuda no cabía y se desbordaba por la derecha.
- La columna de la vista previa tenía mucho sitio libre debajo de la previsualización.

## Cambios por capa

- **`syon-ui` (`views/widgets.rs`):**
  - El formulario separa cada bloque (plataformas, rol, apariencia, estilo y color) con una línea y su título, mediante un
    ayudante local `block`.
  - La dirección para OBS y el manual salen del formulario y pasan a dos tarjetas bajo la vista previa.
  - En el manual, cada comando lleva su ayuda debajo (en vez de al lado), con ancho mínimo cero para que haga salto de línea.
- Sin cambios en `syon-app`, el engine ni los textos (`assets/i18n`): las mismas cadenas, en otro sitio.

## Parches

0001 reserva el frente, 0002 la interfaz y 0003 este cierre.

## Archivos afectados

`crates/syon-ui/src/views/widgets.rs` y `docs/` (`estado.md`, `frentes-hechos.md`, este walkthrough).

## Verificación

- `cargo fmt`, `clippy`, `test`, `docs-check`, `arch-check`, `deny` y `machete`: no ejecutados: el entorno de este trabajo
  no tiene la cadena de Rust y las pruebas las ejecuta el autor.
- Las pruebas existentes de `widgets.rs` no tocan el dibujo, así que no se añadieron nuevas.

## Riesgos conocidos

- No compilado ni visto en pantalla: los usos nuevos son `border_t_1`, `gap_0p5` y `when_some` sobre `v_flex`, que ya
  usa el resto de la interfaz; si el compilador pide ajustar un tipo, será en el ayudante `block`.
- La tarjeta de la dirección y la del manual quedan en la columna derecha; con la ventana estrecha pasan debajo del
  formulario, como ya hacía la vista previa.

## Firma

Firmado: Claude-D · 2026-12-17 · base 978523f · parches 0001 a 0003 · concluido
