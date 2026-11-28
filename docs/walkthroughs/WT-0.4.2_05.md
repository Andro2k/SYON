# WT-0.4.2_05: opciones colables por el texto leído en el adaptador de Kokoro

## Contexto

La revisión del adaptador `syon-tts-kokoro` (parches del TTS ya aplicados, hasta el ADR-0022) encontró que
`spoken_text` quitaba solo los guiones iniciales y luego recortaba los espacios. Con `- --help` el programa
recibía `--help`, y con `- --output-filename=<ruta> hola` recibía una opción que cambia dónde escribe el WAV.
Hoy solo `syon tts <texto>`, que escribe el propio autor, usa el adaptador; el riesgo real llegaba con la lectura
del chat.

## Cambios

- `syon-tts-kokoro`: `spoken_text` quita de golpe los guiones y los espacios del inicio y recorta el final.
  Un texto que se queda vacío da `TtsError::Empty` y no lanza el programa.
- Pruebas: se corrige `un_texto_de_solo_guiones_queda_vacio`, que fijaba como correcto que `- -` diera `-`; se
  amplía la lista de textos hostiles; se añade `los_guiones_con_espacios_no_dejan_pasar_una_opcion`; y se añade
  una prueba con el programa falso que comprueba que con `- --output-filename=<ruta> hola` el WAV sigue
  escribiéndose en la carpeta de audio y el programa recibe una sola opción de salida.

## Parches

- `0001-docs-estado-anotar-la-correcci-n-del-adaptador-de-vo.patch`
- `0002-fix-tts-quitar-de-golpe-los-guiones-y-espacios-inici.patch`
- `0003-docs-walkthrough-cerrar-la-correcci-n-del-adaptador-.patch`

## Archivos afectados

- `crates/syon-tts-kokoro/src/engine.rs`
- `docs/estado.md` y este walkthrough

## Verificación

- Las cuatro pruebas nuevas o corregidas fallan con el código anterior (comprobado) y pasan con la corrección.
- `./validar.sh` más `cargo deny` y `cargo machete` sobre un clon limpio de `origin/master` con los parches
  aplicados con `git am` sin `-3` y su propio `target`. Solo en Linux y solo con el programa falso; no se ha
  probado con `sherpa-onnx-offline-tts` real, así que el efecto exacto de una opción colada en el programa real
  no está medido.

## Riesgos conocidos

- La limpieza del texto del chat que describe el diseño 006 (§6) debe quitar también los guiones iniciales en el
  engine; el adaptador no debe ser la única defensa.
- Hallazgos menores de la revisión sin corregir aquí, anotados como P12: llamadas de disco bloqueantes dentro
  de código asíncrono, `stderr` sin límite de memoria, WAV parcial sin borrar si falla la espera, falta de
  `CREATE_NO_WINDOW` en Windows y que el engine debe redactar `TtsError::Failed` antes de registrarlo, porque el
  adaptador no puede usar el redactor (no depende del engine).
