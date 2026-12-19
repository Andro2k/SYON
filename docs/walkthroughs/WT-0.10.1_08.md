# WT-0.10.1_08: campo para saltar entre pantallas (P113)

## Contexto

La barra de título solo tenía los botones de atrás y adelante y la miga de pan. P113 pedía además un campo para ir a una
pantalla escribiendo su nombre; la barra inferior de estado, que compartía el número, ya se había hecho
([WT-0.10.0_04](WT-0.10.0_04.md)). Base: `d13cb65`.

## Cambios por capa

- **`syon-ui` (`router.rs`):** `Destination::ALL` lista las nueve pantallas en el orden de la barra lateral, con una prueba
  de que no repite ninguna y de que sigue ese orden.
- **`syon-ui` (`shell.rs`):** un `Select` con búsqueda (`SelectState<Vec<SharedString>>`) en la esquina derecha de la barra
  superior, a la izquierda del botón de actualizar. Lista los nombres de las pantallas; al elegir uno se va a esa pantalla
  con `select()`, así entra en el historial y atrás y adelante lo recuerdan, y el campo vuelve a quedar vacío. Al cambiar el
  idioma se renuevan los nombres con `set_items`.
- **`assets/i18n/es/nav.ftl`:** `shell-jump = Ir a…`, el texto del campo y su etiqueta de accesibilidad.

## Parches

0001 toma P113, 0002 el campo y 0003 este cierre.

## Archivos afectados

`crates/syon-ui/src/router.rs`, `crates/syon-ui/src/shell.rs`, `assets/i18n/es/nav.ftl` y `docs/`.

## Verificación

- `cargo fmt --all --check`, `clippy`, `test`, `docs-check`, `arch-check`, `deny` y `machete`: no ejecutados: el entorno de
  este trabajo no tiene la cadena de Rust y las pruebas las ejecuta el autor.
- Prueba nueva escrita, no ejecutada: `all_lista_cada_pantalla_una_vez_y_en_el_orden_de_la_barra_lateral`.

## Riesgos conocidos

- No compilado ni visto en pantalla. El campo es un `Select` de `gpui-component` 0.13.0, no una paleta de comandos: no
  sale con un atajo de teclado ni busca dentro de las pantallas, solo salta entre ellas.
- Su menú, de 200 px, y el campo pueden pedir ajuste de ancho al verlos con la barra de título estrecha.
- Los nombres siguen al idioma al cambiar los ajustes de la interfaz; no se probó el cambio en caliente.

## Firma

Firmado: Claude-C · 2026-12-18 · base d13cb65 · concluido
