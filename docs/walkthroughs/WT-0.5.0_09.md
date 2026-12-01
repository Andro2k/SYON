# WT-0.5.0_09

## Contexto

Cierre de P29 del diseño 006: completar el comando de prueba `syon tts <texto>`,
la espera de una frase y el cierre documental de F4.

## Cambios por capa

- `syon-engine`: `TtsHandle::speak_and_wait` encola una frase con un canal de
  finalización, conserva `speak` sin esperar y devuelve éxito o `TtsError`.
  `Engine::start_tts` permite iniciar los adaptadores para el comando de prueba
  aunque `[tts] enabled` siga apagado.
- `syon`: `Command::Tts` acepta texto de una o varias palabras, `syon tts`
  espera el resultado y sale con código distinto de cero ante errores.
- Documentación: el diseño 006 pasa a `Implementado`, F4 se cierra en el estado
  y la tabla de paridad refleja el comando y el arranque desde `run`.

## Archivos afectados

- `crates/syon-engine/src/tts.rs`
- `crates/syon-engine/src/engine.rs`
- `crates/syon/src/{cli,main,commands}.rs`
- `crates/syon/tests/cli.rs`
- `docs/designs/006-tts.md`
- `docs/designs/README.md`
- `docs/estado.md`
- `docs/requirements/paridad.md`
- `README.md`

## Verificación

- Prueba roja: faltaban `speak_and_wait` y `Command::Tts`.
- Verde: `cargo test --locked -p syon-engine speak_and_wait_devuelve_error_si_falla_la_frase`.
- Verde: `cargo test --locked -p syon tts_acepta_un_texto_completo`.
- Verde: `cargo test --locked -p syon-engine -p syon`.
- `cargo fmt --all --check` pasó después de aplicar `cargo fmt --all`.

## Riesgos conocidos

- El contraste real del programa Kokoro, el paquete de modelo y el español sigue
  pendiente a cargo del autor.
- La reproducción real en Windows y Linux no se pudo verificar en la CI ni en
  este entorno.

## Firma

Firmado: Copilot-V · 2026-12-01 · base 74147ca · P29 · concluido
