# WT-0.9.0_10: la barra lateral como riel de iconos, con miga de pan (P76)

## Contexto

El autor dio el 2026-12-07 una captura de la página de documentación del `Sidebar` de GPUI Kit
(<https://gpui-kit.com/component/sidebar/>) y pidió una barra lateral parecida: un riel estrecho de iconos con el logo
arriba, los iconos agrupados, la cuenta abajo, el botón de plegar en la cabecera de la página junto a una miga de pan, y el
contenido dentro de un marco con borde redondeado. Base: `2b95814`.

## Cambios

- `crates/syon-ui/src/shell.rs` (reescrito):
  - **Riel de iconos** (`Sidebar` de GPUI Kit): empieza plegado; la cabecera lleva el logo (y «SYON» al desplegarse), los
    dos grupos de iconos y, en el pie, el botón de Ajustes con el icono de cuenta, que muestra su nombre al desplegarse.
  - **Cabecera de la página:** el `SidebarToggleButton` pasa de la cabecera de la barra a la de la página, seguido de un
    divisor y de la **miga de pan** «SYON › grupo › pantalla», con la pantalla actual en el color principal.
  - **Título y subtítulo** grandes de la pantalla y todo el contenido dentro de un **marco** con borde y esquinas
    redondeadas. Los esqueletos pierden su título repetido y quedan con el icono y «Próximamente».
- `crates/syon-ui/src/router.rs`: `Destination::group()` dice el grupo de cada destino (para la miga de pan), con una prueba.
- `README.md` del crate y el diseño 016 (subsección «Estructura de la ventana») reflejan la estructura.

## Archivos afectados

`crates/syon-ui/src/shell.rs`, `crates/syon-ui/src/router.rs`, `crates/syon-ui/README.md`,
`docs/designs/016-interfaz-gpui-kit.md`, `docs/estado.md`, `docs/pendientes-hechos.md` y
`docs/walkthroughs/WT-0.9.0_10.md` (nuevo).

## Verificación

**No se compiló ni se probó esta entrega**, a petición del autor, que ejecuta `cargo xtask verify`. Solo se formateó con
`cargo fmt`. El código usa la API de GPUI Kit 0.12.0 tal como la describe la documentación y el código fuente de la
biblioteca, pero **puede traer algún error de compilación** (por ejemplo, en los nombres de los traits importados de
`gpui_kit::component` o en `Button::selected`). Si falla, el mensaje del compilador dice cuál.

## Riesgos conocidos

- No se vio en pantalla: el ancho del riel, la alineación del botón de plegar y de la miga de pan, y cómo queda el botón de
  Ajustes en el pie plegado pueden pedir retoques.
- El logo usa `gallery-vertical-end` del paquete de iconos por defecto, provisional hasta tener el de SYON.
- La barra empieza plegada; el estado no se guarda entre ejecuciones (D7, parche 8).
- Ajustes salió del grupo «Aplicación» de la barra a un botón del pie, por lo que la barra tiene dos grupos de iconos.

## Firma

Firmado: Claude-B · 2026-12-07 · base 2b95814 · parches 0001 a 0003 · sin compilar ni probar a petición del autor; P76 hecho
