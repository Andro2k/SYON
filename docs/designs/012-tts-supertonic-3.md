# Diseño 012: TTS con Supertonic-3 en lugar de Kokoro (F4)

- Estado: Implementado ([WT-0.7.0_05](../walkthroughs/WT-0.7.0_05.md); aceptado por el autor el 2026-12-03, junto con el [ADR-0030](../adr/0030-supertonic-3-sustituye-a-kokoro.md))
- Fase: F4
- Fecha: 2026-12-03
- Origen: P42. Con Sherpa-ONNX 2.x Kokoro no pronuncia el español. El autor decidió el 2026-12-03 sustituirlo por
  Supertonic-3 en lugar de pasar a Piper o a edge-tts, y sustituirlo en lugar de añadirlo al lado.

## 1. Objetivo y alcance

Que SYON lea el chat en español con una voz local, dentro del proceso y sin fonemizador, cambiando solo el motor: la
arquitectura de [diseño 010](010-tts-sherpa-onnx-integrado.md) y de ADR-0025 no cambia.

Dentro:

- Un crate nuevo, `syon-tts-supertonic`, que sustituye a `syon-tts-kokoro` detrás del puerto `TtsEngine`.
- Ajustes `[tts.supertonic]` (voz, velocidad y pasos) en lugar de `[tts.kokoro]`.
- Conversión de cifras a palabras y síntesis frase a frase dentro del adaptador.
- Paquete, manifiesto y verificación (`cargo xtask bundle-tts`) para los archivos de Supertonic-3.
- Retirada de Kokoro del código, de los ajustes y de la documentación viva.

Fuera:

- Reproducir mientras se sintetiza: el audio de un mensaje se entrega entero, igual que hoy.
- Voz propia (Voice Builder), edge-tts y cualquier otro motor.
- Elegir la voz por defecto: lo decide el autor al oírlas.

## 2. Punto de partida

El puerto `TtsEngine`, `AudioClip` y `TtsError` viven en `syon-app`. `syon-tts-kokoro` crea un `OfflineTts` una vez,
sintetiza en `spawn_blocking`, cancela al soltar el future, escribe en un `.wav.part` y lo renombra. El trabajador de
`syon-engine/src/tts.rs` resuelve la carpeta del modelo, hace la cola y los límites, reproduce con `RodioPlayer` y borra el
WAV. Los ajustes de voz están en `[tts.kokoro]` (`voice` y `speed`).

## 3. Pruebas hechas el 2026-12-03

Con el paquete oficial `sherpa-onnx-supertonic-3-tts-int8-2026-05-11` y `sherpa-onnx 2.0.3`, en una máquina de una sola CPU
lenta, por el binding de Python y por el de Rust (un programa desechable fuera del repositorio). Las cifras son de esa
máquina; la del autor será otra.

| Medida | Resultado |
| --- | --- |
| Carga del modelo con la caché del sistema caliente | 0,50 a 0,76 s |
| Carga la primera vez, con el disco frío | 20 s (leer unos 139 MiB de un disco lento) |
| Frecuencia de salida, voces | 44 100 Hz, 10 voces |
| Velocidad con 4, 8 y 16 pasos (audio de 6,14 s) | factor de tiempo real 0,19, 0,34 y 0,63 |
| Frase a frase, 12 llamadas (61,6 s de audio) | 21,2 a 22,3 s; latencia por frase de 1,6 a 2,0 s |
| Un solo bloque de 12 frases (57,6 s de audio) | 18,9 a 21,6 s |
| Avisos del callback en ese bloque | 3 |
| Cancelación devolviendo `false` en un texto de 5 frases | 1 aviso y el audio salió completo (10,22 s) |

Inteligibilidad, medida con el reconocedor Whisper base en lugar de oído: el saludo con tres voces, la frase de chat y la de
acentos se transcribieron idénticas o casi idénticas; en la frase con anglicismos solo falló «follow». Con cifras:
`1.250` y `1250` salieron mal; `mil doscientos cincuenta`, `12.500`, `3,5` y `15%` salieron bien.

API de `sherpa-onnx =2.0.3` comprobada compilando: `OfflineTtsSupertonicModelConfig` (`duration_predictor`, `text_encoder`,
`vector_estimator`, `vocoder`, `tts_json`, `unicode_indexer`, `voice_style`, todos `Option<String>`), `GenerationConfig`
(`sid`, `speed`, `num_steps`, `silence_scale`, `extra`), `extra` como `Option<HashMap<String, serde_json::Value>>` (el
ejemplo de la documentación oficial usa un texto JSON y no compila), el callback `'static` y `sherpa_onnx::wave::write`
para escribir un WAV desde las muestras.

## 4. Arquitectura

`syon-tts-supertonic` depende de `syon-app`, `sherpa-onnx`, `serde_json` y `tokio` (`rt`, `sync`, `time`). Es el mismo crate de
adaptador de hoy con otro motor:

- `SupertonicEngine::new(&TtsSupertonicSettings, &model_dir) -> Result<_, TtsError>` y `with_timeout`.
- Archivos que exige la carpeta del modelo: `duration_predictor.int8.onnx`, `text_encoder.int8.onnx`,
  `vector_estimator.int8.onnx`, `vocoder.int8.onnx`, `tts.json`, `unicode_indexer.bin` y `voice.bin`. Si falta uno, o no hay
  carpeta, el constructor devuelve `TtsError::NotAvailable`.
- Se crea un `OfflineTts` con dos hilos, en CPU, y se reutiliza para todo el programa.
- Cada llamada usa `GenerationConfig` con `sid` (voz), `speed`, `num_steps` y `extra = {"lang": "es"}`.
- La salida sigue siendo un `AudioClip` con un WAV; el nombre se genera como hoy.

El trabajador de `syon-engine` solo cambia el motor que construye y el nombre de la carpeta del modelo
(`supertonic-3-int8-2026-05-11`, junto al ejecutable en `resources/tts/` o, si no está completa, en `models/` dentro de la caché).

## 5. Texto, frases y cancelación

- **Cifras.** Un módulo puro del adaptador convierte en palabras españolas los enteros (con o sin puntos de millar) antes de
  sintetizar. Los decimales, los porcentajes y las horas se dejan al modelo, que los leyó bien. Se cubre con pruebas de
  tabla, incluidos `1.250`, `1250`, `12.500`, `2.000`, `3,5`, `15%` y `21:30`.
- **Frases.** El texto se divide por `.`, `!`, `?` y saltos de línea, y los trozos largos se parten en un máximo de
  caracteres. Cada trozo es una llamada a `generate_with_config`. Entre llamadas se comprueba la cancelación y el plazo, de
  modo que cancelar cuesta como mucho una frase (de 1,6 a 2,0 s en la máquina de prueba).
- **Unión.** Las muestras de todas las frases se unen con una pausa corta y se escriben de una vez con
  `sherpa_onnx::wave::write` en el `.wav.part`, que se renombra al terminar. La longitud de la pausa se afina al oír.
- **Plazo.** `[tts] timeout_seconds` cuenta para el mensaje entero. Al vencer no se empieza la frase siguiente y se descarta
  lo escrito, como hoy.
- **Callback.** Además devuelve `false` en cuanto se cancela, por si el bloque en curso se corta antes de acabar.

## 6. Ajustes

`[tts.supertonic]`:

| Clave | Valores | Por defecto |
| --- | --- | --- |
| `voice` | 0 a 9 | 0, hasta que el autor elija al oír |
| `speed` | 0,5 a 2,0 (fuera de rango vuelve a 1,0) | 1,0 |
| `steps` | 4 a 16 | 8 |

`steps` es la palanca de calidad contra velocidad medida arriba. Una sección `[tts.kokoro]` antigua se ignora sin error y no
se migra, porque los números de voz de Kokoro no equivalen a los de Supertonic; se comprueba en `syon-storage-toml` con una
prueba. El README del modelo habla de diez voces de estilo (M1 a M5 y F1 a F5); cuál es cada número de `voice` no está
comprobado.

## 7. Paquete

El manifiesto de `docs/tts-package-manifest.example.json` pasa a Supertonic-3: nombre `syon-supertonic-spanish`,
`sherpa_onnx` `2.0.3`, `language` `es` y estos archivos, medidos sobre el paquete oficial (archivo
`sherpa-onnx-supertonic-3-tts-int8-2026-05-11.tar.bz2`, 128 774 318 bytes, SHA-256
`82fa96f91c4ef8abaae3a14a3f4153facf88bed821d1f7331cec2700f432c427`):

| Archivo | Bytes | SHA-256 |
| --- | --- | --- |
| `duration_predictor.int8.onnx` | 3 700 147 | `c3eb91414d5ff8a7a239b7fe9e34e7e2bf8a8140d8375ffb14718b1c639325db` |
| `text_encoder.int8.onnx` | 36 416 150 | `c7befd5ea8c3119769e8a6c1486c4edc6a3bc8365c67621c881bbb774b9902ff` |
| `vector_estimator.int8.onnx` | 78 400 833 | `20cd86fa5c6effedfda0e7cffe5b0569ca401c440a0c3a1d72bf39286c0db3fd` |
| `vocoder.int8.onnx` | 25 991 073 | `e923d60f53f95eb1ce235f1dc33ec56d9c057823c96fa6f8acf98f32b0da6152` |
| `tts.json` | 8 253 | `42078d3aef1cd43ab43021f3c54f47d2d75ceb4e75f627f118890128b06a0d09` |
| `unicode_indexer.bin` | 262 144 | `8402ca48e5189a8950138580b0fff64db6f072f24ac07cd54ba8b2fbb9883b30` |
| `voice.bin` | 517 168 | `67d5209b0ee8ce6c74105ffbe12fe6a7628aea3b4ba2fcb308a4a67938a93ce8` |

Además lleva el texto de la licencia del modelo (apartado 8). Las bibliotecas nativas y su verificación no cambian
([WT-0.6.0_07](../walkthroughs/WT-0.6.0_07.md)).

## 8. Licencia

El README del paquete dice que el código de ejemplo va con MIT y que el modelo va con OpenRAIL-M. El `LICENSE` que trae el
paquete (1070 bytes) es el MIT del código y no cubre los pesos. SYON distribuye los pesos, así que:

- El paquete debe incluir el texto completo de OpenRAIL-M, que el README remite a su repositorio de origen; no viene en el
  paquete de Sherpa-ONNX. Es el BigScience Open RAIL-M del 18 de agosto de 2022, un archivo de unos 15 kB que Supertone
  publicó como `LICENSE` en `huggingface.co/Supertone/supertonic-3` (copia idéntica en `supertone-oss-archive`). Su
  apartado 4 exige entregar una copia a quien reciba los pesos e incluir las restricciones del apartado 5 y del Anexo A en
  el acuerdo que rija su uso; el Anexo A prohíbe, entre otras cosas, suplantar a alguien sin su consentimiento y
  difundir contenido generado por máquina sin avisar de forma expresa e inteligible de que lo es.
- Las restricciones de uso de esa licencia deben trasladarse a quien use SYON, y debe avisarse de que el audio es sintético.
  El texto exacto de los términos y del aviso lo decide el autor.
- Esto no es asesoría legal: conviene que el autor lea la licencia antes de distribuir.

## 9. Plan de parches (tras la aceptación)

Cada uno deja el repositorio compilando y en verde:

1. Aceptación: estados de ADR-0030 y diseño 012, y actualización de ADR-0021 y ADR-0025.
2. `feat(tts-supertonic)`: el crate nuevo con el motor, la normalización de cifras, las frases y sus pruebas, más una prueba
   ignorada con el modelo real (`SYON_SUPERTONIC_MODEL_DIR`).
3. `refactor(app)` y `feat(storage-toml)`: `TtsSupertonicSettings` y la sección `[tts.supertonic]`.
4. `refactor(engine)`: el trabajador usa el motor nuevo y la carpeta del modelo nueva; pruebas del engine y de la CLI.
5. `refactor(xtask)`: manifiesto y verificación del paquete.
6. `refactor(tts)`: retirada de `syon-tts-kokoro`.
7. `docs`: `deps.md`, `AGENTS.md`, READMEs, roadmap y estado al día; cierre de P42 y P41.
8. Walkthrough WT-0.7.0_05.

## 10. Criterio de salida

- `cargo fmt --check`, `clippy -D warnings`, `test --workspace --locked`, `xtask docs-check`, `xtask arch-check`,
  `cargo deny check` y `cargo machete` en verde en la CI de Ubuntu y Windows.
- La prueba con el modelo real pasa.
- El autor oye las voces, elige la voz y los pasos por defecto, y confirma que el español suena bien.

## 11. Decisiones del autor

- 2026-12-03: probar Supertonic-3 en lugar de pasar a Piper o a edge-tts, y sustituir Kokoro en lugar de añadirlo al lado.
- 2026-12-04: voz por defecto la 5, tras oír las diez; se dejan los 8 pasos y la pausa de 0,25 s, que no hace falta afinar.

## 12. Riesgos y pendientes

- Licencia OpenRAIL-M no OSI, con restricciones de uso y aviso de contenido sintético (apartado 8).
- Supertone archivó el proyecto: el repositorio `supertone-inc/supertonic` de GitHub (hoy `supertone-oss-archive/supertonic`)
  consta archivado por su dueño desde el 2026-09-09, sin desarrollo ni soporte, y Voice Builder dejó de estar disponible el
  2026-08-31 (comprobado en la página del repositorio el 2026-12-04). Los pesos son fijos y no habrá versión nueva; la
  licencia, en cambio, sigue siendo la del `LICENSE` publicado en Hugging Face.
- Que el español suene bien en Windows y Linux sigue sin confirmarse al oído; el autor eligió la voz 5 y no ve necesario
  afinar la pausa.
- Un mensaje largo espera a que se sinteticen todas sus frases antes de sonar; el límite de caracteres de `[tts] max_chars`
  acota la espera.
- El tiempo de carga con el disco frío (hasta unos 20 s en la máquina de prueba) debe quedar fuera del arranque del engine.
- La conversión de cifras cubre enteros; otras formas (ordinales, fechas, números romanos) se leen como las lea el modelo.
- Otros frentes tocan `syon-engine` y `syon-app` (F7): habrá que reconciliar con ellos antes de cada parche de código.
