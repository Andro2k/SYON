# WT-0.8.0_05: limpieza de la tabla «Pendientes por tomar»

## Contexto

La tabla «Pendientes por tomar» de `docs/estado.md` tenía 66 filas y solo 13 estaban abiertas, así que otra IA tenía que
leerlas todas para encontrar trabajo. El autor pidió que esa tabla solo lleve pendientes.

## Cambios por capa

- **Documentación:** las 53 filas hechas pasan enteras, con su Id, al nuevo `docs/pendientes-hechos.md`; la tabla queda
  con los 13 pendientes abiertos más el nuevo P67 y su introducción explica el movimiento. `AGENTS.md` lista el historial en «Dónde está
  cada cosa» y la regla 11 y el prompt de traspaso mandan mover la fila al cerrarla.
- **P41 y P67:** P41 mezclaba el paquete de Windows (espera la licencia, P50), una decisión sobre la carga del modelo y
  un contraste al oído que el autor ya hizo (P57). P41 queda solo con el paquete, «Bloqueado», y la decisión pasa a P67
  (Autor).
- Sin cambios en ningún crate, en F7 ni en F9.

## Parches

1. `docs(estado): reservar WT-0.8.0_05 y anotar el frente de la limpieza de pendientes`
2. `docs(estado): mover los pendientes hechos a docs/pendientes-hechos.md`
3. `docs(agents): la fila de un pendiente hecho se mueve a docs/pendientes-hechos.md`
4. `docs(estado): aclarar P41 y abrir P67 con lo que no depende de la licencia`
5. `docs(walkthrough): cerrar WT-0.8.0_05`

## Archivos afectados

`docs/pendientes-hechos.md` (nuevo), `docs/estado.md`, `AGENTS.md` y este archivo.

## Verificación ejecutada

- `cargo xtask docs-check`: sin problemas, tras cada parche y tras `git am` sobre un clon limpio de `origin/master`.
- No ejecutado: `cargo xtask verify`, que ejecuta el autor (regla de `AGENTS.md`); los parches solo cambian documentación.
- No hay cambios de dependencias, así que no se repitieron `deny` ni `machete`.

## Riesgos conocidos

- Las filas de «Frentes de trabajo» con estado «Hecho» siguen en `docs/estado.md`; moverlas a un historial aparte sería
  un pendiente nuevo si el autor lo quiere.
- Los Id de las fases que citan un pendiente hecho (por ejemplo P57) ahora se buscan en `docs/pendientes-hechos.md`.

## Firma

Firmado: Claude-D · 2026-12-06 · base 7a97774 · concluido
