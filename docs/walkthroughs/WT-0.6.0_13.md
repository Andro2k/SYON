# WT-0.6.0_13

## Contexto

El autor reportó dos problemas al probar el TTS con mensajes largos (~500 caracteres): la síntesis tardaba demasiado en empezar a sonar (porque se sintetizaba todo el mensaje en un único WAV antes de reproducir) y el límite de `500` caracteres (`MAX_SPEECH_CHARS`) resultaba insuficiente.

## Cambios

- `syon-app/src/tts.rs`: se amplía `MAX_SPEECH_CHARS` de `500` a `2000` caracteres y se añade al trait `TtsEngine` el método por defecto `split_for_streaming`, que permite dividir un mensaje en fragmentos para sintetizarlos y reproducirlos en orden.
- `syon-storage-toml/src/store.rs`: se actualiza la prueba de rango de `tts.max_chars` (`2001` como primer valor fuera de rango).
- `syon-tts-supertonic/src/engine.rs`:
  - `SupertonicEngine::new` usa `default_num_threads()` (`available_parallelism().clamp(2, 6)`) en lugar de fijar `num_threads: 2`.
  - `SupertonicEngine` implementa `split_for_streaming` reutilizando `text::spell_integers` y `text::split_chunks` con `MAX_CHUNK_CHARS` (`150`).
- `syon-engine/src/tts.rs`: `speak_one` solicita los fragmentos con `split_for_streaming` y solapa la reproducción del fragmento actual con la síntesis del siguiente (`join_two`), limpiando cada archivo temporal al salir o si ocurre un error. Se añade la prueba `reproduce_por_fragmentos_en_orden_y_borra_los_temporales`.

## Verificación

Sobre la base `20babc5` (`origin/master`) en Windows (Rust 1.91.1, MSVC):

- `cargo fmt --all --check`, `cargo check --workspace --locked` y `cargo clippy --workspace --all-targets --locked -- -D warnings`: en verde.
- `cargo test -p syon-app -p syon-storage-toml -p syon-tts-supertonic --locked`: pasaron todas las pruebas.
- `cargo test -p syon-engine --lib --test engine_tts --test engine_tts_disabled --test engine_tts_redaction --locked`: **239** pruebas unitarias (incluida la nueva `reproduce_por_fragmentos_en_orden_y_borra_los_temporales`) + **3** binarios de integración de TTS en verde.
- `cargo test --workspace --locked` completo no pudo completarse en el sandbox por `Os 10013` en `engine_overlay_enabled` (restricción de sockets del entorno).
- `cargo xtask docs-check` y `cargo xtask arch-check`: en verde.

## Riesgos conocidos

- El contraste en vivo con el modelo real Supertonic-3 y dispositivo de audio queda pendiente para el autor.
- El valor por defecto de `[tts] max_chars` sigue siendo `200` en `TtsSettings::default()` para no saturar con mensajes largos de chat; quien quiera mensajes de chat más largos puede subir `max_chars` hasta `2000` en `~/.SYON/config/settings.toml`.

## Firma

Firmado: Antigravity-V · 2026-12-05 · base 20babc5 · sin commits (`.git/index.lock` bloqueado en sandbox) · parcial: falta exportar `.patch` y contraste en vivo
