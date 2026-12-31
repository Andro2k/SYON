# ADR-0060: Cliente propio para leer el chat de YouTube

- Estado: Aceptada por el autor el 2026-12-30
- Fecha: 2026-12-30

## Contexto

Piden leer el chat de los directos de YouTube. La API oficial necesita credenciales de Google y tiene cuota; las
librerías revisadas (`youtube_chat`, `brainrot`, `innertube-rs`) usan la misma interfaz interna de la web.

## Decisión

1. Adaptador propio `syon-platform-youtube`, que lee el chat como invitado, sin cuenta ni clave.
2. Solo lectura. Enviar mensajes o moderar necesitaría OAuth y otro ADR.
3. No añade dependencias externas y solo habla con `www.youtube.com`. Acepta un directo o un `@usuario` (se resuelve con `/@usuario/live`).
4. El lector se probó contra directos reales y el engine lo usa como plataforma; la interfaz va después.

## Consecuencias

- La interfaz no está documentada: puede romperse sin aviso y su uso puede chocar con los términos de YouTube.
- El arreglo de esas roturas es nuestro.
