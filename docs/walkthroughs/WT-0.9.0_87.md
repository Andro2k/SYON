# WT-0.9.0_87: ordenar docs/

## Contexto

El autor pidió ordenar `docs/`: `estado.md` pesaba 94 KB y había texto repetido o mezclado. Base: `ab4a45f` de
`ui/design-system`, que incluye el commit `4605d94`.

## Cambios

- **`docs/estado.md`** baja a unos 35 KB: «Frentes de trabajo» queda con los frentes abiertos y los 10 últimos
  cerrados.
- **`docs/frentes-hechos.md`** (nuevo): las 114 filas cerradas más antiguas, enteras y en su orden, más dos filas
  «Pausado» que otros walkthroughs ya habían cerrado (diseños 018 y 021).
- **Walkthroughs 81 y 82:** cada archivo tenía dos documentos de dos IAs con el mismo número. Los de Claude-C pasan a
  `WT-0.9.0_85` y `WT-0.9.0_86`, y se corrigen P111 y P109.
- **Diseño 020:** de «Implementado» a «Aceptado», en su archivo y en el índice.
- **`AGENTS.md`:** enlaza `frentes-hechos.md` y extiende a los frentes la regla 11 de los pendientes.

## Archivos afectados

`AGENTS.md`, `docs/estado.md`, `docs/frentes-hechos.md`, `docs/designs/020-distribucion.md`, `docs/designs/README.md`
y los walkthroughs 81, 82, 85, 86 y este.

## Verificación

`cargo xtask docs-check` sobre cada parche aplicado con `git am`. No cambia código.

## Riesgos conocidos

No se tocaron, y quedan para que el autor decida: el frente «En curso» de P71 (su walkthrough `WT-0.9.0_07` existe
y no tiene firma), las filas viejas «Implementado» y «En parte» de F3 y F2, y la sección «Pendiente de decidir o
verificar», que repite parte de «Pendientes por tomar».

## Firma

Firmado: Claude-B · 2026-12-14 · base ab4a45f · parches 0001 a 0004 · concluido
