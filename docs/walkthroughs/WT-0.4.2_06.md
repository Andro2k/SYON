# WT-0.4.2_06: pruebas en vivo del 2026-11-28 y ADR-0022

## Contexto

El autor aplicó los parches de la identidad propia de Kick y de la corrección del adaptador de Kokoro (`origin/master`
en `2d9e755`), probó la aplicación real y aceptó el ADR-0022. No hay cambios de código; este conjunto solo pone
la documentación al día.

## Cambios

- **ADR-0022** (`rodio` fijado exacto, crate `syon-tts-rodio` detrás del puerto `AudioPlayer`): pasa a
  «Aceptado» en el propio ADR, en el índice de ADR y en el diseño 006, y las filas del TTS y de P4 dejan de decir
  que el reproductor espera esta decisión.
- **P10, identidad propia de Kick:** hecho. Con la aplicación real, un `!p` escrito a mano desde la cuenta de la
  sesión no respondió ni en Kick ni en Twitch, y uno de otra cuenta sí respondió en las dos. No se revisó el
  registro, así que la forma de `GET /users` se da por buena por el comportamiento. El diseño 007 y WT-0.4.2_04 lo
  recogen.
- **Otros contrastes:** se vieron canjes de recompensas en las dos plataformas; la fila de contraste y P7 lo
  anotan y siguen sin verse los demás eventos que no son chat y un inicio de sesión desde cero con navegador.
- **Corrección del adaptador de Kokoro:** la fila anota los hashes que aplicó el autor (`5b70ba4`, `9c71d45` y
  `2d9e755`).

## Parches

- `0001-docs-estado-anotar-el-cierre-de-las-pruebas-en-vivo-.patch`
- `0002-docs-adr-aceptar-el-ADR-0022-de-reproducci-n-de-audi.patch`
- `0003-docs-estado-registrar-las-pruebas-en-vivo-del-2026-1.patch`
- `0004-docs-walkthrough-cerrar-las-pruebas-en-vivo-y-el-ADR.patch`

## Archivos afectados

- `docs/estado.md`
- `docs/adr/0022-reproduccion-de-audio-con-rodio.md` y `docs/adr/README.md`
- `docs/designs/006-tts.md` y `docs/designs/007-identidad-propia-de-kick.md`
- `docs/walkthroughs/WT-0.4.2_04.md` y este walkthrough

## Verificación

- `./validar.sh` más `cargo deny` y `cargo machete` sobre un clon limpio de `origin/master` con los parches
  aplicados con `git am` sin `-3` y su propio `target`. Solo documentación; solo Linux.
- Las pruebas en vivo las hizo el autor en Windows; lo que aquí consta sale de la salida de su terminal.

## Riesgos conocidos

- Las filas del TTS y de P4 pertenecen al frente del TTS: si esa IA las toca a la vez, habrá que rebasar y
  conservar su texto y el estado «Aceptado» del ADR-0022.
- Sigue sin verse en vivo `GET /users` por el registro y el inicio de sesión desde cero con navegador.
