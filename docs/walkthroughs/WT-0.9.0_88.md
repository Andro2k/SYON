# WT-0.9.0_88: voces de Windows y de Edge como motores alternativos

## Contexto

El autor aceptó el diseño 022 y pidió añadir también edge-tts, para quien no quiera usar Supertonic en un equipo limitado.

## Cambios por capa

- `syon-app`: `TtsEngineKind`, `TtsVoiceChoice` y `[tts] engine`, `[tts.windows]`, `[tts.edge]`; `SystemVoice` y
  `SharedVoiceChoice`. `synthesize_with_voice` recibe la voz como texto.
- `syon-storage-toml`: lectura, validación y escritura de los ajustes nuevos.
- `syon-tts-windows` (nuevo): voces del sistema con `Windows.Media.SpeechSynthesis`, entregan WAV. Fuera de Windows
  responde «no disponible».
- `syon-tts-edge` (nuevo): voces de Edge con `edge-tts-rust`, entregan MP3.
- `syon-engine`: elige el motor al crear la voz y la recrea al cambiar `engine`, sin reiniciar; lista voces; guarda motor y voz.
- `syon-ui`: selector de motor en Voz, aviso del motor elegido, lista de voces con probar y usar, y velocidad por motor.
- `rodio` decodifica `mp3`.

## Verificación

`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask arch-check`, `cargo xtask docs-check`, y
`cargo clippy -p syon-tts-windows --target x86_64-pc-windows-msvc -- -D warnings` para el código de Windows, que no se pudo
ejecutar aquí. Pruebas ejecutadas: `cargo test -p syon-storage-toml --lib tts`. No se ejecutó ninguna otra prueba, no se
abrió la interfaz y no se llamó al servicio de Edge ni a las voces de Windows: hay que probarlos en un Windows con internet.
Licencias de las dependencias nuevas revisadas a mano; `cargo deny` no estaba disponible.

Firmado: Claude-C · 2026-12-14 · base ab4a45f · parches 0001 a 0003 · parcial: falta probarlo en Windows (P110)
