# WT-0.9.0_110: encuesta y mensaje fijado de Kick, y top chatters

## Contexto

Con los widgets ya en vivo (WT-0.9.0_106), el autor vio en OBS que el top chatters se desbordaba y que la encuesta y el
mensaje fijado no hacían nada. La encuesta y el fijado no funcionaban porque ningún conector los emitía: el de Kick
descartaba a propósito `PollUpdateEvent` y `PollDeleteEvent` (P24) y no conocía los eventos del mensaje fijado.

## Cambios por capa

- Adaptador de Kick (`syon-platform-kick`): `PollUpdateEvent` pasa a `PollUpdated` (pregunta, opciones con votos,
  duración y tiempo restante), `PollDeleteEvent` a `PollDeleted`, `PinnedMessageCreatedEvent` a `PinnedMessageUpdated`
  (acepta las tres formas en que MiniKick leía el mensaje) y `PinnedMessageDeletedEvent` a `PinnedMessageCleared`. El texto
  del fijado cambia `[emote:id:Nombre]` por `Nombre`. Solo `ChatroomClearEvent` sigue sin modelarse.
- Adaptador de overlays: el top chatters quita las etiquetas de rol, recorta el nombre con puntos suspensivos, baja el
  tamaño del podio y toma como inicial la primera letra, sin el `@`.
- Pruebas: encuesta, fijado en sus tres formas, retirada, encuesta sin opciones y las marcas de emote.

## Parches

0001 reserva, 0002 top chatters, 0003 Kick, 0004 este walkthrough.

## Archivos afectados

`crates/syon-platform-kick/src/events.rs`, `crates/syon-overlay-http/src/pages/widgets/chatters.html`, `docs/`.

## Verificación

- `rustfmt` sobre `events.rs`: correcto.
- `cargo clippy`, `cargo test`, `docs-check`, `arch-check`, `cargo xtask verify` y OBS: no ejecutado: lo ejecuta el autor.

## Riesgos conocidos

- Los campos de los dos eventos salen del código de MiniKick, no de una captura en vivo con SYON. Si Kick los manda
  distinto, el conector registra «evento sin traducir» con la forma del dato (sin textos) y hay que ajustar el nombre del
  campo.
- Twitch sigue sin emitir encuestas ni mensajes fijados: las encuestas de Twitch piden el permiso `channel:read:polls` y
  Twitch no tiene mensajes fijados en su API pública.

## Firma

Firmado: Claude-D · 2026-12-16 · base 1fcb69b · parches 0001 a 0004 · parcial: sin compilar ni probar; lo ejecuta el autor
