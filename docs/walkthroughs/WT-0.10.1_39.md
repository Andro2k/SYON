
# WT-0.10.1_39: quitar claves de traducción y `Engine::kick_identity` sin uso

## Contexto

La revisión de `crates/` del 2026-12-20 (base `cd188e9`) buscó lo que no se usa. Todos los crates se usan, no hay dependencias del
workspace sin uso ni módulos sin declarar. Este parche quita lo que sobraba y no se documenta como API; el resto de candidatos se
deja para decidir (véase «Lo que se dejó»). Base: `64a6aa0` de `ui/design-system`.

## Cambios

- **`assets/i18n/es`:** se quitan 12 claves que ningún código referencia, ni como literal ni compuestas con `format!`: `connect-channel-label`,
  `connect-channel-placeholder` y `connect-channel-required` (`connect.ftl`); `rules-title`, `rules-prefix`, `rules-command-cooldown`,
  `rules-ignored`, `rules-required`, `rules-blocked` y `rules-saved` (`rules.ftl`); `timers-list-label` (`timers.ftl`) y `voice-in-use`
  (`voice.ftl`). Son restos de pantallas que se rehicieron.
- **`syon-engine` (`engine.rs`):** se quita `Engine::kick_identity`, que nadie llamaba. Su comentario decía que la pantalla de conexiones lo
  mostraba, pero `accounts.rs` lee el id con `KickSession::own_user_id`, que sigue en uso. El comentario de `Engine::login` que citaba
  el método dice ahora que la cuenta queda desconocida hasta el siguiente inicio de sesión.

## Lo que se dejó

- `event_from_publication` (Kick) y `event_from_notification` (Twitch): solo las llaman las pruebas, pero los README de los dos crates las
  presentan como la entrada del adaptador (diagramas y tablas de API). Quitarlas obliga a reescribir esos README; el conector usa
  `event_from_publication_with_user_id` y `event_from_notification_for_user`.
- `expect_echo` y `settle_echo` (`chat.rs`), `webhook_stats` y `add_connector`, `add_chat_sender` y `add_reward_catalog` (`engine.rs`) y los
  auxiliares de `ScriptStore` y `needs_script` (`syon-music-youtube`): solo las llaman las pruebas. Pueden ser ganchos de prueba o
  restos de un enfoque anterior; cada uno necesita una decisión.

## Archivos afectados

`assets/i18n/es/{connect,rules,timers,voice}.ftl`, `crates/syon-engine/src/engine.rs` y este walkthrough.

## Verificación

Búsqueda de cada clave y de `kick_identity` en `crates/`, `docs/` y `assets/` (solo quedan menciones en walkthroughs históricos). **No se
ejecutó** `cargo fmt --check`, `clippy`, `cargo test --workspace` ni `cargo xtask docs-check`: el entorno de la IA no tiene Rust. Falta que el
autor compile y compruebe que las pantallas Conexiones, Comandos (reglas generales), Temporizadores y Voz se ven igual.

## Pendiente

La fila para `docs/estado.md` la integra quien coordina (propuesta en el mensaje de entrega).

## Firma

Firmado: Claude-C · 2026-12-20 · base 64a6aa0 · parches 0001 y 0002 · completo
