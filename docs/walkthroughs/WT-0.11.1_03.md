# WT-0.11.1_03: reglas para después de la primera versión

## Contexto

La 0.11.1 se publicó el 2026-12-24 y `AGENTS.md` seguía pensado para construir por fases. Base: `bdf3c89` de `master` con los parches 0001 a 0003 (WT-0.11.1_02). Agente: Claude-D.

## Cambios por capa

- Reglas: sección «Después de la primera versión» en `AGENTS.md`; el diseño previo se exige según el tamaño del cambio.
- Estado: P141 pasa a pendientes hechos y F10 queda sin publicación pendiente.

## Parches

4. `docs(estado)`: abrir el frente.
5. `docs(agents)`: añadir las reglas.
6. `docs(walkthrough)`: cerrar P141 y el frente.

## Archivos afectados

`AGENTS.md`, `docs/estado.md`, `docs/fases.md`, `docs/pendientes-hechos.md`, `docs/frentes-hechos.md` y este archivo.

## Verificación

- `cargo xtask docs-check`: sin problemas en cada parche.
- No ejecutados: `fmt`, `clippy`, `test`, `arch-check`, `deny`, `machete` y `cargo xtask verify`, porque no cambia código.

## Riesgos conocidos

La regla de datos del usuario aplica a cambios futuros; no se revisó si las migraciones actuales ya tienen pruebas con datos antiguos.

## Firma

Firmado: Claude-D · 2026-12-24 · base bdf3c89 · parches 0004 a 0006 · concluido
