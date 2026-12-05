# WT-0.6.0_10

## Contexto

Con F6 contrastada en OBS, el autor encontró tres cosas en el uso real de las recompensas y del registro:

1. La hora de `syon.log` no coincidía con la de su equipo (17:29 en Ecuador salía como 22:29): estaba en UTC.
2. No se podía editar una asociación (ruta del medio, volumen, escala, posición): `rewards add` sustituye la
   asociación entera con los valores por defecto de lo que no se indica, y la duración de una imagen no se podía
   fijar desde ningún comando.
3. Había que escribir a mano el título de la recompensa; pidió poder elegir una ya creada en cada plataforma, y que
   eso estuviera también en la interfaz de la consola (la TUI de `syon run`).

La recompensa con vídeo y sonido que parecía fallar sí funcionaba: el registro mostraba `"Machismo" enviada al overlay`.

## Cambios

**Hora local del registro (`syon-engine`)**

- Las líneas llevan la hora local con milisegundos y desplazamiento (`2026-12-04T17:29:21.639-05:00`). `jiff` pasa
  a dependencia directa de `syon-engine` (ya entraba por `env_logger`); en Windows, con sus funciones por defecto,
  trae `jiff-tzdb`, `jiff-tzdb-platform` y `windows-link`. `cargo deny` pasa. ADR-0006 y `docs/deps.md` al día.

**Editar recompensas (`syon`, `syon-app`)**

- `syon rewards edit <kick|twitch> "<título>"` cambia solo lo indicado: `--media`, `--rename`, `--volume`, `--scale`,
  `--pos` o `--random`, `--duration S` o `--no-duration`. Sin `--rename` conserva el título tal como se guardó
  (una prueba detectó que al nombrarlo con otras mayúsculas se cambiaba). Si el medio nuevo no es una imagen y la
  asociación tenía duración, la quita y lo avisa. `rewards add` acepta ahora `--duration S`.
- `RewardBook::replace` sustituye conservando el sitio y rechaza un título que ya es de otra asociación. Todo pasa
  por `RewardMapping::new`; no se guarda nada si el almacén es ilegible o tiene asociaciones inválidas o repetidas.

**Elegir una recompensa ya creada ([ADR-0034](../adr/0034-listado-de-recompensas-de-las-plataformas.md))**

- `syon-app`: puerto `RewardCatalog`, `PlatformReward`, `CatalogError` y `sort_rewards`.
- `syon-platform-twitch`: `TwitchRewardCatalog` con `GET /helix/channel_points/custom_rewards` (permiso
  `channel:read:redemptions`, que ya se pedía).
- `syon-platform-kick`: `KickRewardCatalog` con `GET /public/v1/channels/rewards`. Exige `channel:rewards:read`, que se
  añade a `DEFAULT_SCOPES`: **una sesión de Kick guardada sin él no se restaura y se pide autorizar de nuevo** una vez.
- `syon-engine`: un catálogo por plataforma, registrado junto al emisor de chat, y `Engine::list_platform_rewards`.
- TUI: `/rewards available [kick|twitch]` muestra la lista numerada (coste, desactivadas, cuáles ya están
  asociadas y con qué archivo) y `#N` sustituye al título en `add`, `edit` y `remove`. También `/rewards edit` y
  la ayuda al día.

## Parches

Sobre la base de abajo, con `git format-patch`:

1. `fix(engine): escribir la hora del registro en hora local`
2. `feat(syon): editar recompensas con rewards edit y poner la duración de una imagen`
3. `feat(engine): listar las recompensas de puntos que ya tiene el canal en Kick y Twitch`
4. `feat(syon): elegir en la TUI una recompensa ya creada con /rewards available y #N`
5. `docs: ADR-0034, WT-0.6.0_10 y estado de las recompensas`

## Archivos afectados

`Cargo.toml`, `Cargo.lock`, `crates/syon-app/src/{rewards,reward_catalog,lib}.rs`,
`crates/syon-platform-kick/src/{api,catalog,config,lib,...}.rs`, `crates/syon-platform-twitch/src/{api,catalog,lib}.rs`,
`crates/syon-engine/src/{engine,logging,reward_catalog,lib}.rs`, `crates/syon-engine/tests/engine_reward_catalog.rs`,
`crates/syon/src/{cli,rewards}.rs`, `crates/syon/src/tui/{commands,mod,state}.rs`, `docs/adr/0034-*.md` y su índice,
`docs/adr/{0006,0014}-*.md`, `docs/deps.md`, `docs/designs/013-*.md`, `docs/estado.md` y este walkthrough.

## Verificación

Sobre un clon limpio de `origin/master` (`0c605b5`) con los cinco parches aplicados con `git am` (sin `-3`) y un
`target` propio, en Linux (Ubuntu 24.04, Rust 1.91.1):

- `cargo fmt --all --check`: pasó.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: pasó.
- `cargo test --workspace --locked`: **878 pruebas, 0 fallos**. Las nuevas: 2 de la hora del registro, 1 de integración
  del engine (catálogo y hora local en el archivo), 2 del registro de catálogos, 2 del puerto, 6 del catálogo de
  Twitch, 5 del de Kick, 2 de `RewardBook::replace`, 12 de la CLI y de `rewards edit` y 6 de la TUI (`#N` y la lista).
- `cargo xtask docs-check` y `cargo xtask arch-check`: pasaron (15 crates).
- `cargo deny check` (0.22.2) y `cargo machete`: en verde. `git diff --check`: limpio.

No se pudo ejecutar: el contraste en vivo con Kick y Twitch reales (P55), ni nada en Windows. Los adaptadores se
prueban con un servidor HTTP local falso, no con las API reales.

## Riesgos conocidos

- **Kick pide autorizar de nuevo** una vez: la sesión guardada no tiene `channel:rewards:read`, así que
  `try_restore` no la reutiliza. Hasta que se autorice, no hay emisor de chat de Kick ni catálogo.
- **Las dos API de recompensas no se contrastaron en vivo** (P55): sus campos salen de la documentación y de clientes
  de terceros. Una entrada sin `id` o sin título se ignora, y un campo ausente no se inventa. Si Kick o Twitch
  responden otra cosa, el error sale en la TUI sin tokens.
- **Twitch solo tiene recompensas de puntos en canales afiliados o socios**: en otro canal responde un 403 y se explica.
- **La lista solo existe en la TUI** (P56): `syon rewards` en la consola plana no arranca el engine.
- **`#N` depende de la última lista** que se pidió: si las recompensas del canal cambian entre pedirla y usarla, `#N`
  puede apuntar a otra; la TUI muestra «#N = «título»» antes de ejecutar para que se vea cuál se usó.
- **Hora local**: si el sistema no informa su zona, `jiff` usa UTC y sale `+00:00`.

## Firma

Firmado: Claude-B · 2026-12-04 · base 0c605b5 · parches 0001 a 0005 · concluido, a falta del contraste en vivo (P55)
