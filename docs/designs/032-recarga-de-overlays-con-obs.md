# Diseño 032: Recarga de overlays con el WebSocket de OBS

- Estado: Aceptado
- Fecha: 2026-12-31
- Fase: F6 (overlays) y F9 (interfaz)

## Contexto

Una fuente de navegador de OBS que carga sin que SYON responda se queda en blanco: no llega a ejecutar la página que
reconecta sola. El usuario tenía que actualizarla a mano.

## Diseño

- SYON se conecta a obs-websocket 5 en `ws://127.0.0.1:<puerto>` y reintenta cada 5 s.
- Al identificarse, pide las fuentes `browser_source` y pulsa `refreshnocache` solo en las que apuntan al servidor de
  overlays de SYON. Las demás no se tocan.
- Si OBS aún carga sus escenas (código 207), reintenta. Con la contraseña rechazada espera 30 s.
- Apagado por defecto. Puerto 4455 y contraseña en `obs.toml` (legible solo por su dueño), sin cambiar `settings.toml`.
- Guardar desde Ajustes → Conexiones aplica en caliente.

## Capas

`syon-app` (tipos), `syon-storage-credentials` (`obs.toml`), `syon-overlay-obs` (protocolo), `syon-engine` y `syon-ui`.

## Salida

Con OBS abierto antes o después de SYON, los overlays aparecen sin tocar OBS.
