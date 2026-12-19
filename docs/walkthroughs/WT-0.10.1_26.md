# WT-0.10.1_26: cierre de P126 y P139

## Contexto

El autor indicó el 2026-12-19 que probó P139 (compilar y probar los temporizadores del
[diseño 031](../designs/031-mensajes-periodicos.md): `syon-engine` y la pantalla «Temporizadores») y P126 (compilar `syon-ui` y
probar el menú de bienvenida), y que compilan y funcionan. Base: `158c39c` de `ui/design-system`.

## Cambios por capa

- **`docs/estado.md`:** salen de «Pendientes por tomar» las filas de P126 y P139. Los frentes de WT-0.10.1_22/24 (P137) y de
  WT-0.10.1_25 dejan de decir que compilar y probar «queda» o «sigue» en P139 y dicen que se cerró.
- **`docs/pendientes-hechos.md`:** las dos filas entran en «Cerrado», con «Confirmado por el autor el 2026-12-19».
- **`docs/frentes-hechos.md`:** pasa la fila cerrada más antigua, porque la tabla de frentes superaría las 10 filas
  «Cerrado» (regla 11 de `AGENTS.md`).

## Parches

`0001` reserva el frente y los dos pendientes, y `0002` cierra y añade este walkthrough.

## Archivos afectados

`docs/estado.md`, `docs/pendientes-hechos.md`, `docs/frentes-hechos.md` y este walkthrough.

## Verificación

- `cargo xtask docs-check`: sin problemas sobre un clon limpio de `ui/design-system` con los dos parches aplicados con
  `git am` y un `target` propio. Se compiló con Rust 1.97.1 (`--ignore-rust-version`) porque el entorno no tiene la 1.100.1.
- No se pudo comprobar nada de lo que el autor probó: el cierre se apoya solo en su confirmación.
- P139 pedía además revisar `cargo xtask verify`: el autor dijo que compila y funciona, pero **no consta** que haya corrido
  la orden completa; la fila lo dice así.

## Riesgos conocidos

- La prueba de los temporizadores fue manual: no hay prueba automática de que el trabajador de chat envíe en el intervalo
  indicado con plataformas reales.
- Siguen abiertos P136 (importador, que incluirá los temporizadores) y los demás pendientes.

## Firma

Firmado: Claude-D · 2026-12-19 · base 158c39c · parches 0001 y 0002 · concluido
