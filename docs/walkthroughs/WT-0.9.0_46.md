# WT-0.9.0_46

## Contexto

Sobre `5cd2fa1` (detectar el canal de Kick por OAuth). Al iniciar sesión, Kick conectaba pero la conexión se quedaba
colgada y `settings.toml` no recibía `chatroom_id`. Dos causas:

- `sync_kick_identity` guardaba `broadcaster_user_id` (el id de usuario de la API oficial) como `kick.channel_id`. El
  conector se suscribe a `channel.{id}` y `chatrooms.{chatroom_id}.v2` con el `channel.id` y el `chatroom.id` de
  `kick.com/api/v2/channels/<slug>`; con un `channel_id` equivocado y sin `chatroom_id`, `KickChannel::known()` no se
  cumplía.
- Ese cliente HTTP no mandaba `User-Agent`, y Cloudflare responde 403 a esas peticiones, así que la consulta que da
  `id` y `chatroom.id` fallaba.

Base: `31bd28d` (punta de `ui/design-system`; el problema nació en `5cd2fa1`). Sin acceso a Kick desde el entorno: solo se probó con servidores locales.

## Cambios

- `syon-engine`: `apply_kick_identity` (en `platforms.rs`) guarda solo el `slug` como `channel`. Los ids de conexión se
  conservan si el canal es el mismo y se borran si cambia, como ya hace `set_platform_enabled`. `sync_kick_identity` la
  usa y deja de escribir `channel_id`. Tres pruebas.
- `syon-platform-kick`: `KickConnector::start_with` crea el cliente HTTP con un `User-Agent` de navegador, que cubre la
  consulta del canal y la negociación en tiempo real. Una prueba comprueba la cabecera. `known()` no cambia.

## Parches

0001 reserva el frente; 0002 identidad en el engine; 0003 `User-Agent` del conector; 0004 este cierre.

## Archivos afectados

`crates/syon-engine/src/platforms.rs` y `engine.rs` (solo `sync_kick_identity` y su importación),
`crates/syon-platform-kick/src/connector.rs` y `README.md`, `docs/estado.md` y este walkthrough.

## Verificación

Antes de rebasar sobre `31bd28d` se ejecutaron `cargo fmt --all --check`,
`cargo clippy -p syon-platform-kick --all-targets --locked -- -D warnings`, `cargo test -p syon-platform-kick --locked`
(110 pruebas) y `cargo xtask docs-check`. Los parches rebasados **no se volvieron a probar**, a petición del autor.
No ejecutado: `cargo test -p syon-engine` y `cargo clippy --workspace --all-targets` (`syon-engine` no compila en el
entorno de trabajo por ALSA y sherpa-onnx), `cargo xtask verify`, `cargo deny` y `cargo machete`: los ejecuta el autor.

## Riesgos conocidos

- El engine sigue sin guardar `chatroom_id` ni `channel_id`: los resuelve el conector en cada arranque. Si Cloudflare
  vuelve a bloquear esa consulta, la conexión no arranca. Guardar en `settings.toml` los ids que resuelve el conector
  evitaría la consulta, pero cruza capas (el conector no escribe ajustes) y queda fuera de este cambio.
- El WebSocket de Centrifugo no lleva `User-Agent` propio.
- Quien ya tenga un `channel_id` guardado con el `broadcaster_user_id` equivocado debe borrar `channel_id` y
  `chatroom_id` de `[kick]` en `settings.toml`: el engine solo los borra si cambia el canal.
- El frente toca `engine.rs` como P71 (Claude-D, en curso): puede haber que reconciliar.

## Firma

Firmado: Claude-B · 2026-12-11 · base 31bd28d · parches 0001 a 0004 · concluido
