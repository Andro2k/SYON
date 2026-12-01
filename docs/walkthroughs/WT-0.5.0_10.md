# WT-0.5.0_10

## Contexto

Cierre de P34. Cuando Kick no tiene credenciales de aplicación, SYON no puede
verificar la identidad propia y excluye esos mensajes de la automatización. El
aviso genérico aconsejaba revisar los campos del feed aun cuando esa no fuera
la causa.

## Cambios

- `ChatAutomation` genera el aviso de identidad desconocida según la plataforma.
- Kick explica que sin credenciales de aplicación no se verifica la identidad
  propia y que, si las credenciales sí están presentes, se revisen los campos
  del feed.
- Twitch conserva su recomendación de revisar los campos del feed.
- Se añadió una prueba que fija la distinción para Kick.

## Archivos afectados

- `crates/syon-engine/src/commands.rs`
- `docs/estado.md`
- `docs/walkthroughs/WT-0.5.0_10.md`

## Verificación

- Prueba roja: `cargo test --locked -p syon-engine aviso_de_identidad_de_kick_distingue_credenciales_de_feed`
  falló al faltar el generador del aviso.
- Prueba verde: el mismo comando pasó con 1 prueba aprobada.
- GET público de Kick desde la configuración local: HTTP 200; `channel_id` y
  `chatroom_id` coinciden con la respuesta actual. No se inició `syon run` ni se
  alteraron los ajustes.
- `./validar.sh`: check, clippy, test (490 aprobadas, 0 fallidas), docs-check,
  arch-check, fmt, deny del workspace y prototipo, y machete, todo en verde.

## Riesgos conocidos

- El texto distingue el caso probable sin inferir si hay credenciales en el
  worker de automatización; la persona puede verificar cuál aplica en el
  aviso de arranque de Kick.
- P35: los IDs configurados coinciden, pero no se observó en vivo un ID
  incorrecto ni el aviso del conector para ese caso.
- P7: suscripciones, regalos y raids requieren que ocurran esos eventos reales;
  no se enviaron mensajes ni se generaron eventos externos en esta tarea.

## Firma

Firmado: Copilot-V · 2026-11-30 · base 843bc03 · P34 · concluido
