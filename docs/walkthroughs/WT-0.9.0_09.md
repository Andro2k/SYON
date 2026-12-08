# WT-0.9.0_09: ruido conocido de GPUI fuera de la consola (P75)

## Contexto

Al abrir y cerrar `syon ui` en Windows, la consola mostraba cada vez el mismo ruido, que el autor volvió a ver el
2026-12-07: ocho errores «El identificador de la ventana no es válido» (`0x80070578` y `0x80040102`, uno de ellos con
«failed to get window placement») al cerrar, y al abrir un error `0x887A002D` («falta un componente del SDK») con un aviso
de DXGI sobre la depuración de DirectX. Salen también con la ventana vacía ([WT-0.9.0_04](WT-0.9.0_04.md)), así que no los
causa la interfaz de SYON; vienen de `gpui-pre-windows` 0.3.15, fijada por `gpui-kit =0.12.0`, y no se pueden arreglar sin
parchear GPUI. Base: `ba8ddc1`.

## Cambios

- `crates/syon-engine/src/logging.rs`: `DualLogger` deja de enviar a la consola, y solo a la consola, los registros que
  cumplen `is_known_console_noise`: un **error sin objetivo** (GPUI lo registra así) cuyo texto lleve alguno de los códigos
  `0x80070578`, `0x80040102` o `0x887A002D`, o el **aviso** del módulo `gpui_windows::directx_devices` sobre la interfaz
  de depuración de DXGI. La lista es corta y exacta a propósito: un error de SYON con el mismo código, otro error sin
  objetivo u otro aviso de DirectX siguen saliendo.
- **El archivo `syon.log` no cambia:** conserva todo, para quien necesite diagnosticar.
- ADR-0006: una línea que anota la excepción.
- Dos pruebas: el ruido conocido se omite y lo que se le parece no.

## Archivos afectados

`crates/syon-engine/src/logging.rs`, `docs/adr/0006-registro-de-diagnostico.md`, `docs/estado.md`,
`docs/pendientes-hechos.md` y `docs/walkthroughs/WT-0.9.0_09.md` (nuevo).

## Verificación

Con Rust 1.100.1 en Linux: `cargo fmt --all`, `cargo clippy -p syon-engine --all-targets --locked -- -D warnings`,
`cargo xtask docs-check` y `cargo xtask arch-check` pasan. Las dos pruebas nuevas se compilaron pero **no se ejecutaron**
(`cargo xtask verify` lo ejecuta el autor), y no se comprobó en Windows que la consola quede limpia.

## Riesgos conocidos

- Los códigos son los que salieron en la máquina del autor; si otra versión de Windows o de GPUI usa otros, volverán a
  salir (y siguen en el archivo). Basta añadirlos a `GPUI_WINDOWS_NOISE_CODES`.
- El motor conoce ahora nombres de GPUI (`gpui_windows`). Es una excepción pequeña y documentada; si crece, conviene moverla a
  una lista configurable.
- No se oculta el aviso de que no hay capa de depuración de DirectX cuando sí falla algo real: solo ese mensaje exacto.

## Firma

Firmado: Claude-B · 2026-12-07 · base ba8ddc1 · parches 0001 a 0003 · P75 hecho; falta que el autor lo vea en Windows
