# WT-0.9.0_43: conexión por plataforma desde Ajustes con diálogo de permisos y reconexión automática

## Contexto

El autor pidió mover la parte de conexiones a Ajustes con un diálogo como el de «Allow access» de las aplicaciones web,
un botón de conexión por plataforma y que, al abrir la aplicación, se reconecte sola lo que ya se conectó antes (P97).
Las decisiones están en [ADR-0045](../adr/0045-conexion-por-plataforma-y-reconexion-automatica.md).

## Cambios por capa

- **`syon-engine`**:
  - `ConnectorRegistry::stop_and_remove` (`connectors.rs`).
  - `Engine::start_platform` y `Engine::stop_platform` (`engine.rs`); `start_platforms` pasa a usar la primera. Antes,
    detener no quitaba el conector del registro y el segundo arranque daba `AlreadyRunning`.
  - `Engine::save_platform` (`settings_loading.rs`), que guarda `enabled` y, en Kick, el canal (y descarta los ids del
    canal anterior si cambia).
  - `required_scopes(platform)` (`platforms.rs`), la lista de permisos que SYON pide.
- **`syon-ui`**:
  - `bridge.rs`: `connect_platform` (guarda el canal, inicia sesión en Kick con el navegador, arranca y solo si sale bien
    guarda `enabled = true`) y `disconnect_platform` (detiene, quita y guarda `enabled = false`). `start_state` unifica
    cómo se cuenta el arranque.
  - `app.rs`: al abrir, si alguna plataforma tiene `enabled = true`, lanza `start_platforms`.
  - `views/connect_dialog.rs` (nuevo): el diálogo.
  - `views/settings.rs`: la página Conexiones, con una fila por plataforma (estado, avisos y botón Conectar o
    Desconectar).
  - `views/connections.rs`: queda solo con los textos y estados compartidos; se elimina la pantalla.
  - `router.rs` y `shell.rs`: se quita el destino `Connections`.
  - `views/dashboard.rs`: el botón «Administrar» de cada plataforma en el panel de inicio (P96) llevaba a la pantalla de
    Conexiones; ahora lleva a Ajustes, donde viven.
- **Textos**: `connect.ftl` nuevo (diálogo y permisos), `settings.ftl`, `connections.ftl` (sin los textos que ya no se
  usan) y `nav.ftl`.

## Decisiones que tomé

- **`enabled` es «conectada la última vez»**: se guarda al conectar con éxito y al desconectar, no al abrir el diálogo,
  así una autorización cancelada o fallida no deja la plataforma marcada.
- **Los permisos del diálogo salen de `required_scopes`**, no se copian; una prueba comprueba que cada permiso tiene su
  explicación en español, así que añadir uno nuevo sin explicarlo hace fallar las pruebas.
- **Los logos**: el de la plataforma es su icono de siempre; el de SYON es una «S» en un recuadro, porque no hay un
  icono de SYON incrustado. Si quieres el logo real, hay que añadir `assets/icons/syon.svg` y usarlo ahí.
- **«Cómo funciona»** abre la página de permisos de cada plataforma (`docs.kick.com/scopes/scopes` y
  `dev.twitch.tv/docs/authentication/scopes/`). El de Kick lo vi citado en otra documentación; el de Twitch lo escribí
  de memoria: conviene abrirlos una vez.
- **El enlace** solo aparece cuando el engine lo da (Kick y Twitch lo emiten al esperar el navegador): antes de pulsar
  «Permitir acceso» no hay enlace que enseñar.
- **Cancelar** cierra el diálogo, pero no interrumpe una autorización ya lanzada: el engine espera en su hilo y, si la
  persona autoriza después, la plataforma se conecta igualmente.
- **Reconectar al abrir usa el mismo arranque de siempre**: si la sesión de Twitch ya no se puede renovar, abre el
  navegador para autorizar.
- No toqué `engine.rs` más allá del arranque y la parada de una plataforma. P71 sigue como «En curso» en `estado.md`
  pero su código (`kick_session.rs`, `rebind_kick_session`) ya está en `master`; la fila parece haber quedado sin
  cerrar.

## Verificación

- No ejecutado: **este entorno no tiene el toolchain de Rust**, así que no se corrió `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`,
  `cargo xtask docs-check`, `cargo xtask arch-check`, `cargo deny check` ni `cargo machete`. Lo ejecuta el autor
  (`cargo xtask verify`). Las API de `Dialog`, `Input`, `Tag` y `ClipboardItem` se leyeron en el código de GPUI Kit, no
  se compilaron.
- Comprobado a mano: que todas las claves `t!` que usa el código existen en los `.ftl` y que no sobra ninguna de
  `connect`, `connections`, `settings`, `nav` ni `permission`; que los enlaces de los documentos existen; que las llaves
  y los paréntesis de los archivos `.rs` cambiados están equilibrados.
- Pruebas nuevas, sin ejecutar: 1 en `connectors.rs` (`stop_and_remove`), 1 en `platforms.rs` (`required_scopes`), una
  ampliación de `engine_ui_settings.rs` (`save_platform` y `stop_platform`), 1 en `bridge.rs` (`start_state`) y 3 en
  `connect_dialog.rs` (cada permiso tiene explicación, el desconocido no, y los enlaces de documentación). Se ajustó
  `router.rs` (8 destinos). El diálogo y la página en sí no tienen pruebas: son GPUI.

## Riesgos conocidos

- Al no haber compilado, puede haber errores de tipos o ajustes de `rustfmt`, sobre todo en `connect_dialog.rs`
  (`Dialog`, `Input`, el portapapeles) y en `settings.rs` (los botones dentro de `SettingField::render`).
- **A mirar en pantalla**: que el diálogo se vea como el de la referencia; que se cierre solo al conectar; que el
  botón de cada fila cambie entre Conectar y Desconectar; y que reconectar al abrir funcione con una sesión guardada.
- Al desconectar y volver a conectar, los emisores de chat y los catálogos que la plataforma registró al arrancar no se
  quitan (ver ADR-0045): si el chat envía dos veces o el catálogo se duplica, hay que desregistrarlos por plataforma.
- Si hay `enabled = true` pero no hay credenciales de la aplicación (compilación sin `SYON_*`), la reconexión
  automática falla y lo cuenta el estado de la plataforma, sin diálogo.

## Firma

Firmado: Claude-sin-etiqueta · 2026-12-10 · base 846afd9 · parches 0001 a 0007 · concluido
