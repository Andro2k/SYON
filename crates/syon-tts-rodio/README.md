# syon-tts-rodio

Adaptador del puerto `AudioPlayer` de [`syon-app`](../syon-app/README.md) con `rodio` (ver
[ADR-0022](../../docs/adr/0022-reproduccion-de-audio-con-rodio.md) y el
[diseño 006](../../docs/designs/006-tts.md)). Es el único crate que conoce `rodio`.

## Qué hace

- Implementa `AudioPlayer` con `RodioPlayer::new(&TtsAudioSettings)`; el volumen de `[tts.audio]` es fijo
  desde que se construye.
- `play` suena el WAV entero en un hilo propio, sin bloquear el runtime, y vuelve cuando termina. Si el
  futuro se suelta antes (por ejemplo al parar la voz), el hilo corta el sonido.
- Valida el archivo antes de abrir el dispositivo: un WAV dañado o ausente da `PlayError::Decode` aunque no
  haya audio. Abre el dispositivo por defecto en cada frase y lo cierra al terminar.
- Sin dispositivo, o con uno cuya configuración no se puede leer (lo que da ALSA sin tarjeta de sonido),
  da `PlayError::NoDevice`. Otros fallos del dispositivo dan `Failed` con un texto propio en español.

## Qué no hace

- No borra el WAV: es de quien lo recibió del motor.
- No hace cola ni mezcla varias frases: el trabajador del engine llama a `play` una vez cada vez.
- No elige dispositivo ni lo mantiene abierto entre frases.

## Requisitos

- Compilar en Linux exige `libasound2-dev` y `pkg-config`; en tiempo de ejecución, `libasound2`. Windows
  no necesita nada más.

## Pruebas

Cubren la lectura del WAV (válido, dañado y ausente), el mapeo de errores del dispositivo, el rango del
volumen y la señal de corte al soltar el futuro. **No se oye nada en las pruebas:** reproducir de verdad
exige un dispositivo, así que oír el sonido en Windows y en Linux, y la espera final de 150 ms antes de
cerrar el dispositivo, quedan a cargo del autor.
