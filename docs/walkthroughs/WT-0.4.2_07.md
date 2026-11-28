# WT-0.4.2_07: revisión cruzada de los conectores (P2, primera parte)

## Contexto

Primera parte del pendiente P2. Se revisaron los conectores de Kick y Twitch, el cliente de Helix, el
bucle de reconexión y `redact.rs`. Dos hallazgos se corrigen aquí; el resto queda como pendientes nuevos.
Base: `origin/master` en `84400dc`.

## Cambios por capa

- **`syon-app`:** `Backoff::reset_if_stable(connected_for, stable_after)` y `STABLE_AFTER` (30 s). El
  reinicio de la espera ya no ocurre al conectar, sino al comprobar cuánto duró la conexión.
- **`syon-platform-kick`:** `connect_async` ahora tiene plazo (`Timing::connect_timeout`, 15 s); antes un
  servidor que aceptaba el TCP y no contestaba dejaba la tarea esperando al sistema con el estado en
  `Connecting`. Además usa `reset_if_stable` (`Timing::stable_after`).
- **`syon-platform-twitch`:** usa `reset_if_stable`. Antes una conexión cortada al instante repetía cada
  segundo la validación del token y las ocho suscripciones.
- **Documentación:** ADR-0015 y 0017 y los README de Kick y Twitch.

## Parches

- `0001-docs-estado-tomar-la-revisi-n-cruzada-P2-y-anotar-su.patch`
- `0002-fix-app-reiniciar-la-espera-de-reconexi-n-solo-tras-.patch`
- `0003-fix-kick-poner-plazo-a-la-apertura-del-WebSocket.patch`
- `0004-fix-kick-reiniciar-la-espera-de-reconexi-n-solo-tras.patch`
- `0005-fix-twitch-reiniciar-la-espera-de-reconexi-n-solo-tr.patch`
- `0006-docs-adr-documentar-la-espera-de-reconexi-n-tras-una.patch`
- `0007-docs-walkthrough-cerrar-la-revisi-n-cruzada-de-los-c.patch`

## Archivos afectados

`crates/syon-app/src/{backoff,lib}.rs`, `crates/syon-platform-kick/src/connector.rs`,
`crates/syon-platform-twitch/src/connector.rs`, `docs/adr/{0015,0017}-*.md`, los README de Kick y Twitch,
`docs/estado.md` y este archivo.

## Verificación ejecutada

- Clon limpio de `origin/master` (`84400dc`), `git am` de los parches 0001 a 0006 sin `-3` y `target` propio:
  `./validar.sh` en verde con **427 pruebas aprobadas, 0 fallidas** (422 de base más 5 nuevas): `clippy`,
  `test`, `docs-check`, `arch-check`, `fmt`, `deny`, `deny` del prototipo y `machete`.
- Cada prueba de espera o de plazo nueva se hizo fallar a propósito quitando su arreglo, y pasa con él.
- `cargo-deny` se ejecutó en la 0.21.0 y `cargo-machete` en la 0.9.1, no en las versiones verificadas
  (0.22.1 y 0.10.1), porque estas exigen un rustc más nuevo que 1.91.1.

## Riesgos conocidos y hallazgos sin corregir

Pasan a la tabla de pendientes (P13 a P16):

- Kick: si falla la suscripción al feed del chat, solo se registra y el estado sigue en `Connected`.
- Twitch: las ocho suscripciones se crean en serie, cada llamada con hasta 30 s de plazo. Si EventSub
  exige crearlas pronto tras la bienvenida, podrían quedar fuera: por confirmar con su documentación.
- `redact.rs`: `is_quote` incluye `\`, así que un valor que contenga una comilla escapada se corta ahí y
  el resto no se oculta; un secreto con espacios también se trunca. Leído en el código, sin prueba.
- Kick: los envíos por el WebSocket no tienen plazo; `Backoff` no tiene *jitter*.

No se revisó a fondo la traducción de eventos ni F1. Sin `unwrap`, indexado ni conversiones peligrosas en
el código de producción de eventos, frames, mensajes y APIs (búsqueda con `grep`).
