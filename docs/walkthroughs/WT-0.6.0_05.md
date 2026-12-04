# WT-0.6.0_05

## Contexto

Cierra la implementación de F6 (P37, [diseño 009](../designs/009-servidor-de-overlays.md)). Cuando se retomó, el
servidor Axum, las catorce páginas, los ajustes `[overlay]`, el token, `widgets.sqlite3` y el arranque del chat y de
las alertas de recompensas en `Engine::start` ya estaban hechos (tareas 1 a 8 y la mitad de la 9 del
[plan](../superpowers/plans/2026-11-30-servidor-de-overlays.md)). Faltaba la otra mitad de la tarea 9, el servicio
de widgets del engine, y la tarea 10, los comandos `syon overlay`.

## Cambios

**Engine (`syon-engine`)**

- `widgets.rs` (nuevo): `WidgetState` guarda las reglas sin runtime ni I/O (recibe un evento y un instante y
  devuelve una `Reaction` con lo que hay que publicar, responder y guardar) y `WidgetService` la conecta con el bus
  (consumidor `widgets`), el publicador del overlay, el chat y `WidgetStateStore`.
  - Comandos configurables de los widgets: `!shoutout <canal>`, `!combo`, `!death` (`+`, `-`, `+N`, `-N`, `add`,
    `sub`, `set N`, `reset`), `!score` (`win`, `loss`, `set W L`, `reset`), `!topchatters [reset]`, `!timer`
    (`5m`, `1h30m`, `1:30`, `pause`, `resume`, `stop`) y `!cronometro` (`start`, `pause`, `resume`, `reset`).
  - Permisos: rol mínimo de `[overlay.widgets]` (moderador por defecto), mensajes propios aceptados
    (`is_self == Some(true)`, D9), usuarios ignorados y frases bloqueadas de `[chat]`, y el widget tiene que estar
    activo. No tocan el enfriamiento de F3 (`ChatAutomation`).
  - Chatters del día: por día UTC, con exclusión de bots (`bot_users`) y de comandos (salvo `include_commands`),
    siete días de retención, tope de 5 000 personas por día y publicación y guardado cada segundo, no por mensaje.
    El cambio de día se detecta aunque no llegue ningún mensaje.
  - Combo (por plataforma, con el límite de tiempo de los ajustes) y explosión de emotes (mínimo, plataformas y 200 ms
    entre explosiones, hasta 20 emotes).
  - Encuesta y mensaje fijado: `PollUpdated` pasa a un `PollState` con instante absoluto de fin; borrar o terminar
    publica el estado vacío. Visibilidad y contadores se publican al arrancar para que una página nueva reciba su
    estado.
  - Una respuesta al chat que empiece por el prefijo de comandos se descarta, para no reentrar por el eco.
  - Si `widgets.sqlite3` no se puede leer, los widgets arrancan en blanco y **no guardan nada** en esa sesión; los
    fallos de guardado se avisan una vez por racha.
- `overlay.rs`: `OverlayRuntime` arranca también `WidgetService` y recibe un `ChatHandle`; nueva
  `overlay_urls(paths)` que arma las direcciones de las catorce páginas con el puerto de `settings.toml` y el token.
- `paths.rs`: `AppPaths::widgets_file()`. `commands.rs` y `overlay_chat.rs`: `plain`, `parse_command` e `is_command`
  pasan a `pub(crate)` para reutilizarlos.

**Binario (`syon`)**

- `syon overlay urls`: las catorce direcciones con su token (avisa si `[overlay] enabled` es falso).
- `syon overlay token --regenerate`: crea un token nuevo sin imprimirlo; sin `--regenerate` es un error.
- `syon run` dice `overlays: http://127.0.0.1:<puerto>` sin el token, o que no arrancaron si estaban activados.

## Parches

Exportados con `git format-patch` sobre la base de abajo:

1. `feat(engine): servicio de widgets con comandos, chatters, combo y explosión de emotes`
2. `feat(engine): overlay_urls arma las direcciones de las catorce páginas`
3. `feat(syon): comandos syon overlay urls y syon overlay token --regenerate`
4. `docs: cerrar F6 con WT-0.6.0_05, estado, paridad y diseño 009`

## Archivos afectados

`crates/syon-engine/src/{widgets,overlay,overlay_chat,commands,paths,engine,lib}.rs`,
`crates/syon-engine/tests/{engine_recovery,engine_overlay_enabled,engine_overlay_disabled}.rs`,
`crates/syon/src/{cli,commands,main}.rs`, `docs/estado.md`, `docs/requirements/paridad.md`,
`docs/designs/009-servidor-de-overlays.md`, `docs/designs/README.md` y este walkthrough. Sin dependencias nuevas.

## Verificación

Sobre un clon limpio de `origin/master` (`a724dd3`) con los parches aplicados con `git am` (sin `-3`) y un `target`
propio, en Linux (Ubuntu 24.04, Rust 1.91.1):

- `cargo fmt --all --check`: pasó.
- `cargo check --workspace --locked` y `cargo clippy --workspace --all-targets --locked -- -D warnings`: pasaron.
- `cargo test --workspace --locked`: **797 pruebas, 0 fallos** (38 del servicio de widgets, 2 de `overlay_urls`,
  5 nuevas de la CLI y las de integración del engine actualizadas).
- `cargo xtask docs-check` y `cargo xtask arch-check`: pasaron (14 crates).
- `cargo deny check` (0.22.2): advisories, bans, licencias y fuentes en verde. `cargo machete`: sin dependencias
  sin usar.

No se pudo ejecutar: el contraste en vivo con OBS (P51), ni en Windows. Las páginas son JavaScript y se prueban por
su contrato, no ejecutándolas.

## Riesgos conocidos

- **Avatar del shoutout:** no se muestra (P52); el diseño lo pedía y no se concretó de dónde sale.
- **Chatters y la cuenta propia:** los mensajes del streamer cuentan; si SYON responde desde esa misma cuenta, sus
  respuestas suman al streamer. Se evita poniendo la cuenta en `bot_users`.
- **Token regenerado con `syon run` en marcha:** el servidor sigue con el token anterior hasta reiniciarlo; el
  comando lo dice.
- **Guardado de chatters:** se escribe en el almacén cada segundo con mensajes nuevos, abriendo SQLite en cada
  guardado dentro de la tarea del consumidor; es poco, pero está en el hilo del runtime.
- **Encuesta terminada:** la página recibe el estado vacío; no hay fase de resultados.

## Actualización del 2026-12-04

Tras entregar los parches, el autor confirmó en OBS que los enlaces de `syon overlay urls`, el chat y los demás
widgets funcionan. Eso cubre buena parte de P51; sigue sin contrastarse la página de recompensas (alerta de imagen,
vídeo y audio con volumen). El avatar del shoutout sigue en P52. Los parches ya estaban aplicados en `master`
(`23d5f2f` a `731b106`); esta actualización solo toca documentación.

## Firma

Firmado: Claude-B · 2026-12-04 · base a724dd3 · parches 0001 a 0004 · parcial: falta el contraste de las recompensas en OBS (P51, el resto ya contrastado el 2026-12-04) y el avatar del shoutout (P52), anotados en `docs/estado.md`
