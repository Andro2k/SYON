# ADR-0059: Controles multimedia de Windows y dispositivo de salida elegible

- Estado: Aceptado
- Fecha: 2026-12-24

## Contexto

La música de SYON sonaba sin que Windows la reconociera: ni el panel de volumen ni las teclas multimedia la veían. La
música y la voz salían siempre por el dispositivo predeterminado.

## Decisión

- Puerto `MediaSession` y adaptador `syon-media-windows` sobre System Media Transport Controls. Los controles se piden
  a un `MediaPlayer` de Windows que no reproduce nada, para no depender del identificador de una ventana y que el
  adaptador viva en el engine.
- `tts.audio.output_device` y `music.output_device` en `settings.toml`, por nombre; vacío es el predeterminado. Si el
  dispositivo no está, suena en el predeterminado y queda en Registros.

## Consecuencias

- Un cambio de salida vale desde la pista o la frase siguiente.
- Dos dispositivos con el mismo nombre no se distinguen.
- Al no estar empaquetada la aplicación, Windows puede rotular el control como aplicación desconocida. Darle nombre
  exige un `AppUserModelID` en el acceso directo del instalador.
