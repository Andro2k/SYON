# WT-0.4.2_10: puesta al día de la documentación

## Contexto

Una revisión de la documentación contra el código y contra `origin/master` (`970b0f6`) encontró varias partes
desfasadas tras los cambios del 2026-11-28: el contraste en vivo, la identidad propia de Kick, el TTS, las
revisiones cruzadas y la confirmación del autor de que la CI de Windows pasa en verde. No hay cambios de código.

## Cambios

- `docs/estado.md`:
  - «Dónde estamos» se reescribe como un resumen por fase, de F0 a F4, con sus walkthroughs, diseños y ADR. Antes
    seguía en F1 y decía que los comandos iban en otro diseño.
  - Tres filas decían «falta que el autor aplique los parches» con los parches ya aplicados.
  - El frente del job de Windows y P6 pasan a «Hecho» con la confirmación del autor, y se quita el punto
    equivalente de los pendientes de decidir o verificar.
  - La convención de nombres de los walkthroughs incluye F3 (`0.4.x`).
- `README.md`: el estado ya no dice «F0 completa».
- `docs/roadmap.md`: el motor de TTS pasa de decisión pendiente a la nueva sección «Decisiones tomadas».
- `docs/requirements/paridad.md`: Kick, Twitch, chat unificado y comandos recogen el contraste en vivo, y el TTS
  pasa a «En curso» con lo ya hecho.
- ADR-0022 y su fila del índice: «Aceptada», como el resto de los ADR.

## Parches

- `0001-docs-estado-anotar-el-frente-de-puesta-al-d-a-de-la-.patch`
- `0002-docs-estado-poner-al-d-a-D-nde-estamos-y-las-filas-q.patch`
- `0003-docs-poner-al-d-a-el-README-el-roadmap-la-paridad-y-.patch`
- `0004-docs-walkthrough-cerrar-la-puesta-al-d-a-de-la-docum.patch`

## Archivos afectados

- `docs/estado.md`, `README.md`, `docs/roadmap.md`, `docs/requirements/paridad.md`
- `docs/adr/0022-reproduccion-de-audio-con-rodio.md` y `docs/adr/README.md`
- este walkthrough

## Verificación

- `./validar.sh` más `cargo deny` y `cargo machete` sobre un clon limpio de `origin/master` con los parches
  aplicados con `git am` sin `-3` y su propio `target`. Solo documentación; solo en Linux.
- `docs-check` comprueba los enlaces nuevos de «Dónde estamos». Lo que dice el texto sale de los walkthroughs,
  los diseños y la salida de las pruebas en vivo del autor; no se ha vuelto a ejecutar nada contra las plataformas.

## Riesgos conocidos

- «Dónde estamos» y la paridad vuelven a desfasarse con cada frente nuevo: quien cierre un frente debe
  actualizarlos en el mismo parche que el walkthrough.
- Las filas del TTS y de P4 no se han tocado: son del frente del TTS y las actualiza esa IA.
- El plan de F3 de Codex en `docs/superpowers/plans/` no figura en ningún índice; el autor decide si se conserva.
