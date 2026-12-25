# WT-0.11.2_06: controles multimedia de Windows y salida de audio

## Contexto

El autor pide que Windows reconozca la música que suena en SYON y poder elegir por dónde salen la música y la voz.
Base: `fc2f424` de `ui/0.11.2`. Agente: Claude-C.

## Cambios por capa

- `syon-app`: puerto `MediaSession`, `OutputSelection` y el ajuste `output_device` de voz y música.
- `syon-media-windows` (nuevo): título, artista, miniatura, estado y los botones reproducir, pausar, siguiente y
  anterior (ADR-0059).
- `syon-music-rodio` y `syon-tts-rodio`: suenan en el dispositivo elegido o, si no está, en el predeterminado.
- `syon-engine`: conecta los controles con la música y aplica la salida al cambiar los ajustes.
- `syon-ui`: selector «Salida» en Voz y junto al volumen en Música.
- `syon-storage-toml`: guarda las dos salidas.

## Parches

1. `feat(audio)`: elegir el dispositivo de salida.
2. `feat(music)`: controles multimedia de Windows.

## Verificación

- `fmt`, `clippy --all-targets -D warnings` de `syon-ui`, `syon-engine`, `syon` y los adaptadores tocados, en Linux.
- `clippy` de `syon-media-windows` para `x86_64-pc-windows-msvc`: compila, sin ejecutarse.
- Pruebas de `syon-app`, `syon-storage-toml`, `syon-tts-rodio`, `syon-music-rodio` y `xtask`; `docs-check` y
  `arch-check`.
- No ejecutados: pruebas de `syon-engine` y `syon-ui`, `deny`, `machete` y la prueba en Windows.

## Notas propuestas para la 0.11.2

- Windows muestra la canción que suena en SYON y sus teclas multimedia la controlan.
- La música y la voz pueden salir por el dispositivo que elijas.

## Riesgos conocidos

Sin probar en Windows. El control puede aparecer como aplicación desconocida.

## Firma

Firmado: Claude-C · 2026-12-24 · base fc2f424 · parches 0001 y 0002 · completo, a falta de probarlo en Windows
