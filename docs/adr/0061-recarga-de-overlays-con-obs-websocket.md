# ADR-0061: Recargar los overlays con el WebSocket de OBS

- Estado: Aceptada por el autor el 2026-12-31
- Fecha: 2026-12-31

## Contexto

Una fuente de navegador que no cargó no se recupera sola.

## Decisión

Adaptador propio `syon-overlay-obs` sobre obs-websocket 5, con dependencias que el workspace ya tiene. Es opcional,
solo local y solo recarga las fuentes de SYON.

## Consecuencias

El usuario activa una vez el servidor WebSocket de OBS y copia la contraseña en SYON.
