# WT-0.4.2_21: identidad y relevos entre IAs

## Contexto

El autor delega tareas en varias IAs que reciben las mismas instrucciones. A veces dos reciben casi la misma
tarea y a veces una se queda a medias sin que conste quién hizo qué. Pidió que cada IA se identifique con una
etiqueta (por ejemplo `Claude-D`), que anote qué empezó, en qué sigue y si terminó, y que firme al concluir.
Base: `origin/master` en `8c9801d`. Solo toca documentación y reglas.

## Qué se comprobó

- **La columna «Responsable» solo lleva el modelo:** de las 25 filas de la tabla de frentes, 21 dicen «Claude», una
  «Gemini», una «Codex» y dos «Autor». No hay forma de saber qué instancia de Claude hizo cada cosa.
- **Un reclamo solo se ve cuando el autor aplica el parche:** la regla 8 pedía anotar el frente «en el primer
  parche», y ese parche no existe para las demás IAs hasta que el autor lo aplica. Dos IAs que empiezan a la
  vez no se ven.
- **Los números de walkthrough se pueden duplicar:** en la tanda anterior elegí `WT-0.4.2_20` mirando solo cuál
  era el último; sin una reserva, otra IA podría haber elegido el mismo.
- **Filas a medias:** P12 llevaba «En curso» por un único punto que dependía del engine, y nada decía si el
  resto estaba terminado.
- **Qué ya estaba bien y se conserva:** frente en el primer parche, editar solo las filas propias, pendientes
  con estado y walkthrough al cerrar.

## Cambios

- **`AGENTS.md`:**
  - Regla 8: la etiqueta `<IA>-<letra>` la asigna el autor en el encargo; la IA no la elige. Sin etiqueta usa
    `<IA>-sin-etiqueta` y lo avisa. Va en las tablas, en el trailer `Agente:` y en la firma.
  - Regla 9: antes de empezar se comprueba que nadie más tiene la tarea o los mismos archivos; si es así, no se
    empieza y se avisa. El primer parche toca solo `docs/estado.md`, se entrega el primero y reserva el número
    del walkthrough.
  - Regla 10: solo se editan las filas propias; «Pausado» deja escrito qué está hecho y qué falta; solo el
    autor libera o reasigna una fila ajena.
  - Regla 11: concluir exige comprobaciones finales pasadas o listadas como no ejecutadas; un resto se abre como
    pendiente nuevo y el walkthrough termina con una firma.
  - Reglas 3 y 6: el trailer `Agente:` va antes de la coautoría, que sigue siendo el último trailer, y el
    walkthrough incluye la firma.
- **`docs/estado.md`:** introducción de las dos tablas con la etiqueta y el estado «Pausado»; prompt de traspaso
  con la comprobación previa, la etiqueta en su última línea, el trailer y la firma; P12 pasa a «Hecho» y su
  punto abierto se abre como P26. Las filas anteriores no se reescriben.
- **`docs/designs/006-tts.md`:** la nota del parche 6 apunta a P26 en vez de a P12.

No se añadió una tabla de registro de etiquetas: las dos tablas de `docs/estado.md` ya son el registro, y una
tercera se desfasaría.

## Parches

- `0001-docs-estado-anotar-el-frente-de-identidad-y-relevos-.patch`
- `0002-docs-agents-etiqueta-por-IA-reserva-del-walkthrough-.patch`
- `0003-docs-estado-aplicar-etiquetas-y-pausas-a-las-tablas-.patch`
- `0004-docs-walkthrough-cerrar-la-identidad-y-los-relevos-e.patch`

## Verificación ejecutada

Clon limpio de `origin/master` (`8c9801d`), `git am` de los parches sin `-3` y `target` propio:

- `cargo xtask docs-check`: sin problemas, tras cada parche.
- `cargo xtask arch-check` y `cargo fmt --all --check`: sin problemas con los cuatro aplicados.
- No se repitieron `clippy`, `test`, `deny` ni `machete`: los cuatro parches solo cambian Markdown y el código
  del workspace no cambia. La última pasada completa fue la del WT-0.4.2_20, con 463 pruebas.

## Riesgos conocidos

- **Las instrucciones comunes viven fuera del repositorio.** El bloque de «Flujo de trabajo, validación y
  entregables» que reciben todas las IAs no se puede cambiar desde aquí; hay que añadirle las líneas de
  etiqueta y firma, o remitir a las reglas 8 a 11 de `AGENTS.md`.
- **Dos IAs que arranquen a la vez siguen sin verse** hasta que el autor aplique el primer parche de la
  primera. Lo reduce que ese parche sea solo de `docs/estado.md` y salga el primero, y que el encargo lleve
  la etiqueta y la tarea; no lo elimina.
- **Nada lo hace cumplir.** Si una IA olvida la etiqueta, la firma o el trailer, la CI no lo detecta. Se podría
  añadir a `cargo xtask docs-check`: filas «En curso» sin etiqueta y walkthroughs nuevos sin sección «Firma».
- Las etiquetas anteriores a este cambio no existen: lo hecho hasta ahora queda como «Claude», «Gemini» o
  «Codex».
- Este cambio salió firmado `Claude-sin-etiqueta` porque el encargo no traía etiqueta; el autor asignó después
  la etiqueta `Claude-C` (regla 8).

## Firma

Firmado: Claude-C · 2026-11-29 · base 8c9801d · parches 0001 a 0004 · concluido

Los commits de esta tanda llevan el trailer `Agente: Claude-sin-etiqueta`, de antes de recibir la etiqueta.
