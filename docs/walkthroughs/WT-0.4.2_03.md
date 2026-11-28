# WT-0.4.2_03: pendientes por tomar y prompt de traspaso genérico

## Contexto

Tras confirmar en vivo los comandos de Kick y Twitch (WT-0.4.2_02), el autor pidió que el prompt de
traspaso se pueda pegar tal cual a cualquier IA, sin completar la última línea, y que `docs/estado.md` diga
qué IA hizo o está haciendo cada cosa y ofrezca pendientes nuevos para tomar.

## Cambios

- `docs/estado.md`: la fila de la revisión de F3 pasa a «Hecho» con los hashes aplicados; las filas de chat,
  comandos y contraste, y los pendientes afectados, recogen lo verificado en vivo el 2026-11-28 y lo que sigue
  sin verse.
- `docs/estado.md`: nueva sección «Pendientes por tomar» con ids `P1` a `P9`, estados (Libre, En curso,
  Bloqueado, Autor, Hecho) y la columna «IA o persona». Los pendientes libres son la identidad propia de
  Kick (P1), la revisión cruzada de lo no revisado (P2), los dos riesgos de la automatización (P3) y el
  diseño de F5 (P5); el TTS (P4) espera la aceptación del autor y el resto son del autor.
- `docs/estado.md`: el prompt de traspaso se reescribe en siete pasos. La IA elige la tarea (o la que
  se añada al final), se anota con su nombre, entrega parches validados, actualiza la tabla con lo que
  descubra y deja un prompt de traspaso si termina a medias. La columna «Responsable» de los frentes pasa a ser
  el registro de quién hizo qué.
- `AGENTS.md` (regla 8) y «Cómo retomar el trabajo»: mencionan la tabla de pendientes.

## Parches

- `0001-docs-estado-cerrar-la-revisi-n-de-F3-y-anotar-el-fre.patch`
- `0002-docs-estado-registrar-el-contraste-en-vivo-del-2026-.patch`
- `0003-docs-estado-tabla-de-pendientes-por-tomar-y-prompt-d.patch`
- `0004-docs-walkthrough-cerrar-el-frente-de-traspaso.patch`

## Archivos afectados

- `docs/estado.md`, `AGENTS.md`
- `docs/walkthroughs/WT-0.4.2_02.md` y `WT-0.4.2_03.md`

## Verificación

- `./validar.sh` (incluye `docs-check`), más `cargo deny` y `cargo machete`, sobre un clon limpio de
  `origin/master` con los parches aplicados con `git am` sin `-3` y su propio `target`. No hay cambios de código.
- El prompt nuevo no se ha probado con ninguna otra IA; conviene pegarlo en una y revisar si elige bien el
  pendiente y se anota.

## Riesgos conocidos

- Las IAs que no pueden ejecutar `git` ni compilar solo podrán hacer diseño, documentación o revisión; el prompt
  se lo indica, pero depende de que lo cumplan.
- Dos IAs pueden tomar el mismo pendiente a la vez si no han hecho `git pull`; por eso el primer parche anota la fila,
  y el segundo en llegar tiene que rebasar y elegir otro.
