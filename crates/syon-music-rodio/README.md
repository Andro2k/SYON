# syon-music-rodio

Adaptador del puerto `MusicPlayer` de [`syon-app`](../syon-app/README.md) con `rodio` y `symphonia` (ver
[ADR-0031](../../docs/adr/0031-reproduccion-de-musica-con-rodio-y-symphonia.md) y el
[diseño 011](../../docs/designs/011-musica-y-playlists.md)). Con [`syon-tts-rodio`](../syon-tts-rodio/README.md),
es el único crate que conoce `rodio`.

## Qué hace

`RodioMusicPlayer` suena una pista a la vez en el dispositivo de salida por defecto, con pausa, reanudación,
volumen (de 0 a 100) y posición.

- **Desde memoria.** Recibe los bytes de la pista (`TrackAudio`) y los decodifica con un `Cursor`: no escribe ningún
  archivo, ni temporal.
- **Formato.** AAC-LC en MP4, normal o fragmentado, que es lo que sirve YouTube. No abre Opus en WebM.
- **`play` es un futuro.** Se resuelve cuando la pista termina, y soltarlo (al saltar una pista) la corta al
  instante. Suena en un hilo propio, sin bloquear el runtime.
- **Sin dispositivo no entra en pánico:** da `MusicPlayerError::NoDevice`; un audio que no se entiende, `Decode`
  (se comprueba antes de abrir el dispositivo).

## Pruebas

Comprueban la decodificación de dos audios de 0,3 s incluidos como texto hexadecimal (un MP4 normal y uno
fragmentado con `sidx`), el rechazo de lo que no es audio, el recorte de un MP4 y el camino sin dispositivo. No
oyen nada: en un equipo con salida de audio la pista de prueba suena a volumen 0.
