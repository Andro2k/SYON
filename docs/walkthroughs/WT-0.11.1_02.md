# WT-0.11.1_02: aligerar el estado del proyecto

## Contexto

El autor empezó a leer la documentación en Obsidian y `docs/estado.md` costaba de leer. Base: `bdf3c89` de `master`. Agente: Claude-D.

## Cambios por capa

- Documentación: la tabla detallada de fases pasa a `docs/fases.md`; `docs/estado.md` conserva fase, estado y lo que falta. La fila de F10 apunta ahora a 0.11.1, como P141.
- Reglas: `AGENTS.md` enlaza `docs/fases.md`.

## Parches

1. `docs(estado)`: abrir el frente.
2. `docs(estado)`: mover el detalle de las fases.
3. `docs(walkthrough)`: cerrar el frente.

## Archivos afectados

`docs/estado.md`, `docs/fases.md`, `AGENTS.md`, `docs/frentes-hechos.md` y este archivo.

## Verificación

- `cargo xtask docs-check`: sin problemas en cada parche y en un clon limpio con `git am`.
- No ejecutados: `fmt`, `clippy`, `test`, `arch-check`, `deny`, `machete` y `cargo xtask verify`, porque no cambia código.

## Riesgos conocidos

Quien cambie una fase debe actualizar los dos archivos.

## Firma

Firmado: Claude-D · 2026-12-24 · base bdf3c89 · parches 0001 a 0003
