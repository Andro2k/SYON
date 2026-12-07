# WT-0.9.0_07 — P71: la identidad de Kick al iniciar sesión con otra cuenta (engine de P11)

Agente: Claude-D. Estado: **parcial** (la suite completa de `syon-engine` no se ejecutó; ver Verificación).

## Contexto

Con la aplicación en marcha, `Engine::login(Kick)` guardaba la sesión nueva pero no cambiaba nada de lo ya
arrancado: la celda `OwnUserId` conservaba el id de la cuenta anterior, y el emisor de chat y el catálogo de
recompensas seguían con los tokens de la anterior (que además podían renovarse y guardarse encima de los de la
cuenta nueva en `credentials.toml`).

## Cambios por capa

- **syon-platform-kick** (`identity.rs`): `OwnUserId` numera sus resoluciones. `resolve_own_user_id` deja la
  celda desconocida al empezar e invalida las anteriores; una que llegue tarde no pisa el id nuevo ni avisa en
  falso. Ahora devuelve el `JoinHandle` de la tarea para poder abortarla.
- **syon-engine**: módulo `kick_session.rs` (`KickSession::bind`): vuelve a identificar la cuenta, aborta la
  identificación anterior y registra emisor y catálogo con la sesión nueva (sustituyen a los anteriores). Se usa
  al arrancar y en `Engine::login(Kick)` con el conector en marcha. `Engine::kick_identity()` expone el id (para
  la pantalla de conexiones de P65). `SenderRegistry::clear_sender` evita que quede el emisor viejo si el nuevo no
  se puede crear.

## Archivos

`crates/syon-platform-kick/src/identity.rs`; `crates/syon-engine/src/{kick_session.rs (nuevo), engine.rs, chat.rs,
reward_catalog.rs (get → pub(crate)), lib.rs}`.

## Verificación ejecutada (toolchain 1.100.1)

- `cargo fmt --all --check`: correcto.
- `cargo clippy -p syon-engine -p syon-platform-kick --all-targets --locked -D warnings`: correcto.
- `cargo test -p syon-platform-kick --locked`: 103 pruebas correctas (2 nuevas de la guardia de generación).
- `cargo test -p syon-engine --lib -- kick_session clear_sender`: 4 pruebas nuevas correctas. Al quitar
  `previous.abort()` la prueba principal falla, y vuelve a pasar al restaurarlo.

## No ejecutado

- `cargo test -p syon-engine` completo (se interrumpió), `cargo check --workspace`, `docs-check`, `arch-check`,
  `test --workspace`, `deny`, `machete`, `xtask verify`: los ejecuta el autor.
- Cada parche por separado no se validó; solo el conjunto.
- `Engine::login` (una línea que llama a `rebind_kick_session`) no tiene prueba propia: exigiría un conector en
  marcha y la identificación real saldría a la API de Kick. Lo cubre `KickSession` con un resolvedor falso.

## Riesgos

Si iniciar sesión devuelve la sesión ya guardada (`Restored`), también se vuelve a enlazar: es inocuo pero hace
una petición de identidad. Falta la pantalla (P65) y un «cerrar sesión» en el engine.
