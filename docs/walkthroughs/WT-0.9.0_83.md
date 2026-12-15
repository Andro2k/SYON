# WT-0.9.0_83: borrados y baneos en el overlay de chat

## Contexto

Sigue el [diseño 021](../designs/021-overlay-de-chat.md). Un mensaje borrado seguía en pantalla en OBS.

## Cambios por capa

- Aplicación: eventos de mensaje borrado y usuario retirado.
- Motor y adaptador: se publican y la página quita las tarjetas.

## Parches

0007 (borrados y este walkthrough).

## Archivos afectados

`syon-app/src/overlay.rs`, `syon-engine/src/overlay_chat.rs`, `syon-overlay-http/src/{json.rs,pages/chat.js}`, `docs/`.

## Verificación

- Parches anteriores (WT-0.9.0_82 y sus arreglos): el autor informa de que pasaron.
- Este cambio (clippy, pruebas, `cargo xtask verify`, OBS): no ejecutado: lo ejecuta el autor.

## Riesgos conocidos

El baneo se empareja por nombre visible. Sin compilar.

## Firma

Firmado: Claude-D · 2026-12-14 · base cd8ec75 · parche 0007 · parcial: sin verificar; faltan los avisos de suscripción
