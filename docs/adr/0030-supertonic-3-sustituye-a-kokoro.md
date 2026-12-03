# ADR-0030: Supertonic-3 sustituye a Kokoro como motor de TTS

- Estado: Propuesta. El autor decidió el principio el 2026-12-03; falta que acepte este texto y el
  [diseño 012](../designs/012-tts-supertonic-3.md)
- Fecha: 2026-12-03

## Contexto

[ADR-0021](0021-motores-de-tts-como-procesos-externos.md) dejó a Kokoro como único motor de voz y
[ADR-0025](0025-sherpa-onnx-integrado.md) lo integró en el proceso con `sherpa-onnx`. Al probar el paquete con el modelo
real ([WT-0.6.0_04](../walkthroughs/WT-0.6.0_04.md), P42) apareció un problema que no tiene arreglo pequeño: Sherpa-ONNX 2.0
quitó espeak-ng y piper-phonemize por su licencia GPL, y con `kokoro-multi-lang-v1_0` el idioma lo decide ahora un
léxico. El paquete solo trae léxicos de inglés y chino, así que las palabras españolas se descartan y el audio sale casi
vacío. P42 recogía tres salidas (un léxico español con reglas, un fonemizador propio en Rust o un modelo que ya traiga
léxico español), cada una con su ADR.

El autor preguntó el 2026-12-03 si convenía pasar a Piper o a edge-tts. Sherpa-ONNX documenta además Supertonic-3, un
modelo con español nativo que no usa fonemizador ni léxico: el texto entra por un índice de caracteres Unicode. Su binding
de Rust existe en `sherpa-onnx =2.0.3`, la versión que SYON ya fija. El 2026-12-03 se probó con el modelo real, por Python y
por Rust (ver el [diseño 012](../designs/012-tts-supertonic-3.md), apartado 3): carga en menos de un segundo con la caché
del sistema caliente, genera varias veces más rápido que el tiempo real en una CPU lenta y su salida se transcribe con
fidelidad con un reconocedor de voz. La calidad de la voz al oído no está comprobada.

## Decisión

1. Supertonic-3 pasa a ser el único motor de TTS de SYON y sustituye a Kokoro. Se mantiene lo decidido en ADR-0025: la
   síntesis va dentro del proceso con `sherpa-onnx` (`OfflineTts`), enlazado en modo compartido, con las bibliotecas y el
   modelo en el paquete y con versión y sumas de comprobación fijadas.
2. El adaptador pasa de `syon-tts-kokoro` a `syon-tts-supertonic`, detrás del mismo puerto `TtsEngine`. No se mantiene
   Kokoro al lado.
3. El español se pide con `lang = "es"` en `GenerationConfig::extra`. SYON no incorpora fonemizador ni léxico propios, de
   modo que P42 se cierra por esta vía.
4. El adaptador convierte en palabras las cifras que el modelo lee mal y sintetiza el mensaje frase a frase, para poder
   cancelarlo y respetar el plazo (diseño 012, apartado 5).
5. Los pesos del modelo van con la licencia OpenRAIL-M. El paquete de SYON incluirá su texto completo y los términos de uso
   de SYON trasladarán las restricciones que impone.

## Alternativas consideradas

- Quedarse con Kokoro y escribir un fonemizador español propio, que rellene `GenerationConfig::phoneme_codepoints`: conserva
  el modelo, pero SYON mantendría un fonemizador del español y su calidad dependería de él. En el issue #3731 de
  sherpa-onnx un colaborador propuso un frontend español integrado para Kokoro; no se pudo confirmar que se haya publicado.
- Piper con Sherpa-ONNX 2.x: tiene el mismo problema, porque sus voces también dependían de espeak-ng. Sin léxico, informes
  de terceros hablan de silencio o de audio deformado, y la documentación oficial solo da un léxico para inglés. Además cada
  voz de Piper tiene su propia licencia.
- Piper original, o Sherpa-ONNX 1.x con espeak-ng: traen código GPL, que ADR-0021 ya descartó.
- edge-tts: es un servicio no oficial de Microsoft, necesita red y ha cambiado sus requisitos de acceso más de una vez
  (ADR-0021). Va contra la voz local de ADR-0025. Podría añadirse más adelante como motor opcional detrás del puerto, con
  el aviso de que puede dejar de funcionar.
- Mantener Kokoro y añadir Supertonic-3: duplica crates, paquetes y ajustes, y Kokoro no suena en español.

## Consecuencias

- El español suena sin fonemizador. El modelo carga en menos de un segundo con la caché caliente (Kokoro tardaba unos 13 s
  la primera vez) y el paquete comprimido pesa unos 123 MiB frente a unos 334 MiB.
- Licencia: OpenRAIL-M no es una licencia aprobada por la OSI. Impone restricciones de uso que hay que trasladar a quien use
  SYON y pide avisar de que el audio es sintético. El `LICENSE` que trae el paquete de Sherpa-ONNX es MIT y solo cubre el
  código de ejemplo, no los pesos; el texto de OpenRAIL-M no viene en él y hay que tomarlo del repositorio del modelo. El
  autor debe revisar esas condiciones antes de distribuir.
- Riesgo de abandono: según espejos no oficiales del modelo, Supertone anunció en julio de 2026 que archivaba el proyecto y
  no habrá más desarrollo. No se pudo verificar en la fuente. Los pesos son fijos y funcionan sin red, pero no habrá
  correcciones; el paquete de SYON lleva su propia copia verificada por SHA-256.
- Las cifras en dígitos se leen mal con frecuencia (`1.250` y `1250` salieron mal; `mil doscientos cincuenta` salió bien),
  de modo que el adaptador las convierte en palabras.
- Con Supertonic una devolución `false` del callback no recorta el bloque en curso: se cancela por frases.
- `GenerationConfig::extra` es un `HashMap<String, serde_json::Value>`, así que el adaptador depende de forma directa de
  `serde_json`, que el workspace ya usa. La documentación oficial de Sherpa-ONNX muestra otro tipo y no compila con `2.0.3`.
- Cambian los ajustes: desaparece `[tts.kokoro]` y aparece `[tts.supertonic]`, con voz de 0 a 9, velocidad y pasos.
- Sustituye la decisión de motor único Kokoro de ADR-0021 y la elección de Kokoro de ADR-0025; el resto de ADR-0025
  (integración en el proceso, modo compartido, paquete y sumas fijadas) sigue vigente. Al aceptar este ADR se actualizan los
  estados de esos dos.
