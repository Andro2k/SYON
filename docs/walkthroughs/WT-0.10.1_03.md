# WT-0.10.1_03: calendario y paginador del Registro

## Contexto

En la pantalla de Registro el calendario dejaba elegir cualquier día y el menú desplegable de ejecuciones, con decenas de
ellas, se salía de la ventana. El autor pidió usar fechas deshabilitadas para que solo se puedan elegir los días con
registros y, si ayudaba, el paginador. Base: `cf11281`.

## Cambios por capa

- **`syon-ui` (`views/logs.rs`):**
  - El `DatePicker` se crea con `disabled_matcher`: deshabilita todo día que no esté en un conjunto compartido
    (`Arc<Mutex<BTreeSet<Date>>>`). El conjunto lo rellena `loaded()` con el día de arranque de cada ejecución, el mismo
    criterio con que ya filtraba `pick_day`, y se actualiza cada vez que cambia el archivo.
  - El menú de ejecuciones se sustituye por `Pagination`: una página por ejecución (las del día elegido si hay día), de la
    más reciente a la más antigua. Solo aparece si hay más de una. A su izquierda, un pie con la hora de arranque de la
    ejecución que se lee.

## Parches

0001 reserva el frente, 0002 el cambio y 0003 este cierre.

## Archivos afectados

`crates/syon-ui/src/views/logs.rs` y `docs/`.

## Verificación

- `cargo fmt --all --check`, `clippy`, `test`, `docs-check`, `arch-check`, `deny` y `machete`: no ejecutados: el entorno de
  este trabajo no tiene la cadena de Rust y las pruebas las ejecuta el autor.
- Sin pruebas nuevas: es código de interfaz.

## Riesgos conocidos

- No compilado ni visto en pantalla. La firma del cierre de `disabled_matcher` y de `Pagination::on_click` sale del código
  de `gpui-component` 0.13.0.
- Un día solo cuenta si en él arrancó una ejecución: las líneas de una ejecución que cruza la medianoche se leen desde el
  día en que arrancó.
- El calendario y el paginador salen en inglés («December», «Previous»): `gpui-component` 0.13.0 no trae el español.
- Con el calendario abierto, un día nuevo aparece al volver a abrirlo.

## Firma

Firmado: Claude-C · 2026-12-17 · base cf11281 · concluido
