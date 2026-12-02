# WT-0.6.0_04

## Contexto

Cierre parcial de P41: migrar el adaptador TTS de un ejecutable externo al crate
Sherpa-ONNX integrado y preparar un paquete empaquetado.

## Cambios

- `syon-tts-kokoro` usa `OfflineTts` de `sherpa-onnx = 2.0.3`.
- Se eliminaron las rutas manuales de programa y modelo de los ajustes.
- La resolución busca primero los recursos junto al ejecutable y usa `cache/models`
  como fallback portable.
- `xtask bundle-tts` valida tamaño y SHA-256 de los recursos del paquete.
- El modo compartido evita el problema rlib observado al compilar Sherpa-ONNX en Windows.

## Revisión del 2026-12-02

Tras rebasar la rama sobre `origin/master` (`1ccd910`) se revisó con el modelo
`kokoro-multi-lang-v1_0` real descargado y Rust 1.91.1.

Corregido en esta rama:

- `syon-engine/tests/engine_tts_redaction.rs` fallaba: dependía del programa
  externo falso. Se reescribió para el motor integrado.
- Clippy (`-D warnings`) fallaba por tres `.into()` redundantes en el adaptador y
  `log` quedó sin usar; la descripción del crate seguía hablando de un proceso
  externo.
- La síntesis no se cancelaba al soltar el future, `timeout_seconds` dejó de
  aplicarse y el WAV se escribía directamente en su ruta final. Ahora hay
  cancelación por callback, `KokoroEngine::with_timeout` y escritura `.wav.part`
  con renombrado.

Hallazgo sin resolver (P42): con Sherpa-ONNX 2.x el idioma lo decide el léxico y
`lang = "es"` se ignora (el binding avisa de que `kokoro-lang` está obsoleto). El
paquete solo trae `lexicon-us-en`, `lexicon-gb-en` y `lexicon-zh`, así que la frase
«Hola, esta es una prueba de voz en español.» descarta como OOV `esta`, `una`,
`prueba`, `de`, `voz` y `español`, y el audio sale casi vacío. El hablante 53 es
válido (`voices.bin` trae 54 voces) y la síntesis no falla, pero no hay español
audible hasta decidir cómo fonemizarlo.

## Verificación

Con el modelo real, en Linux (el contraste en Windows y al oído sigue pendiente):

- `cargo fmt --all --check`: sin diferencias.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: sin avisos.
- `cargo test --workspace --locked`: 531 pruebas pasan, 0 fallan, 1 ignorada.
- La prueba ignorada con el modelo real
  (`SYON_KOKORO_MODEL_DIR=<carpeta> cargo test -p syon-tts-kokoro -- --ignored`)
  pasa: síntesis, plazo vencido y ningún `.wav` ni `.part` residual.
- `cargo xtask docs-check` y `cargo xtask arch-check` (12 crates): sin problemas.
- `cargo deny check` y `cargo machete`: no se ejecutaron en este entorno.
- Medidas: la primera carga del modelo tardó unos 13 s y las siguientes unos 2,3 s;
  una frase corta se sintetiza en unos 1,5 s. `Engine::start` carga el modelo de
  forma síncrona.

## Pendiente externo

- Decidir y construir la fonemización del español (P42).
- Generar el paquete Windows real con el modelo y la librería, y contrastar la voz
  al oído.
- Decidir si la carga del modelo sale del arranque del engine.
- El paquete puede cerrar P41 solo después de incluir y verificar estos recursos.
