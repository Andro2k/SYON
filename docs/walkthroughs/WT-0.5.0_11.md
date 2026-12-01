# WT-0.5.0_11

## Contexto

Cierre de P28, el «Plan de parches» del [diseño 008](../designs/008-recompensas.md) (F5, recompensas), que
estaba pausado a la espera de la biblioteca de SQLite (P33). El autor eligió `rusqlite` el 2026-11-30 y este
tramo hace lo que faltaba: el adaptador `syon-storage-sqlite` (parche 3), el cableado de `RewardService` con
`LogOverlay` en `Engine::start` y `syon rewards list|add|remove` (parche 5) y el cierre (parche 7). Los
parches 2 y 4 ya estaban en [WT-0.5.0_07](WT-0.5.0_07.md). Las miniaturas (parche 6) son de F9 y pasan a P38.

Al empezar, P33 seguía en «Autor» y el [ADR-0024](../adr/0024-biblioteca-sqlite-para-recompensas.md) en
«Propuesta»; se paró hasta que el autor decidió y se continuó con su decisión.

## Cambios

**Decisión (P33, ADR-0024).** `rusqlite =0.42.0` con `bundled` y **sin funciones por defecto**. El ADR proponía
permitir la licencia Zlib por `foldhash`, pero `foldhash` solo llega por `hashlink`, que trae la función `cache`
(una caché de sentencias preparadas que el adaptador no usa). Sin ella no entra y `cargo deny` pasa sin tocar
`deny.toml`, así que no se añadió ninguna excepción de licencia. El ADR recoge las dos medidas y el cambio de 7
paquetes nuevos a 5.

**Almacenamiento (`syon-storage-sqlite`, nuevo).**

- `SqliteRewardStore` implementa `RewardStore` sobre `rewards.sqlite3`. La ruta llega por constructor y no
  guarda conexiones: abre el archivo en cada operación.
- `save` reemplaza todo el contenido en una sola transacción (`BEGIN IMMEDIATE`); si algo falla, las
  asociaciones anteriores siguen. `load` abre el archivo solo para leer y no crea nada si no existe.
- Una fila inválida (plataforma desconocida, título vacío, extensión no admitida, volumen o escala fuera de
  rango, posición o duración incorrectas) se descarta **una a una** con un aviso que nombra la fila y el título,
  nunca la ruta del medio, y las demás se cargan.
- Un archivo que no es SQLite, está dañado o tiene un esquema más nuevo (`PRAGMA user_version`) da
  `RewardStoreError::Invalid` y ni `load` ni `save` lo tocan.
- `db.rs` separa la apertura de la conexión y el control de versión para que F6 los reutilice en
  `widgets.sqlite3` (diseño 009, D10).

**Engine.**

- `Engine::start` lee `rewards.sqlite3` y arranca el `RewardService` (consumidor `rewards` del bus) con
  `LogOverlay`, que solo registra la alerta hasta que exista el overlay de F6. No puede hacer fallar el
  arranque: sin archivo no crea nada y uno ilegible se avisa y se arranca sin asociaciones, sin tocarlo. Lo que
  el almacén descartó y las claves repetidas (gana la primera) quedan en el registro.
- `AppPaths::rewards_file()` y `Engine::reload_rewards()`. Este último vuelve a leer el archivo sin parar el
  servicio, como pide el diseño 008 (sección 5); además era la única forma de leer el campo del servicio.
- El bus tiene ahora siempre el consumidor `rewards`; `engine_recovery` lo cuenta.

**Binario.** `syon rewards list` muestra las asociaciones y marca las que apuntan a un archivo que no existe;
`add <kick|twitch> "<título>" <archivo> [--volume N] [--scale N] [--pos X,Y|--random]` crea la asociación o
sustituye la de la misma recompensa, con la ruta absoluta y un aviso si el archivo no existe aún; `remove` la
quita. No arrancan el engine. `add` y `remove` **no escriben** si el archivo es ilegible o si `load` descartó
asociaciones inválidas o repetidas, porque guardar reemplaza todo y las perdería en silencio; `list` las
muestra como avisos. Lo que escribe la persona sale por la consola sin caracteres de control.

## Archivos afectados

- `Cargo.toml`, `Cargo.lock` y `docs/deps.md` (fila de `rusqlite`; el engine y el binario nombran el adaptador).
- `crates/syon-storage-sqlite/` (nuevo: `Cargo.toml`, `README.md`, `src/{lib,db,store}.rs`) y `AGENTS.md`
  (solo la lista de crates).
- `crates/syon-engine/`: `Cargo.toml`, `README.md`, `src/{engine,paths,rewards}.rs` y las pruebas
  `tests/engine_rewards.rs`, `engine_rewards_unreadable.rs`, `engine_rewards_absent.rs` y `engine_recovery.rs`.
- `crates/syon/`: `Cargo.toml`, `README.md`, `src/{cli,commands,main,rewards}.rs` y `tests/cli.rs`.
- `docs/adr/0024-*.md` y `docs/adr/README.md`, `docs/designs/008-recompensas.md`,
  `docs/requirements/paridad.md`, `docs/estado.md` y este walkthrough.

## Verificación

- Clon limpio de `origin/master` (`a381cca`), con los parches aplicados con `git am` sin `-3` y su propio
  `target`: `./validar.sh` en verde (`check`, `clippy -D warnings`, `test --workspace --locked`, `docs-check`,
  `arch-check`, `fmt`, `deny` del workspace y del prototipo y `machete`): **545 pruebas aprobadas, 0 fallidas**.
  También los tres comandos del prototipo que solo ejecuta la CI (`fmt --check`, `clippy -D warnings` y
  `test --locked`, 35 pruebas).
- Para que cupiera en el disco de la máquina se ejecutó con `CARGO_PROFILE_DEV_DEBUG=0` y `CARGO_INCREMENTAL=0`;
  no cambia lo que se compila, solo la información de depuración.
- Pruebas nuevas: 15 del adaptador, 3 unitarias y 3 de integración del engine, 39 del binario (24 ya
  existían) más 3 del ejecutable real con una carpeta personal falsa (solo Unix).
- Mutaciones, cada una con su prueba en rojo: guardar sin transacción, guardar sin comprobar la versión del
  esquema, abortar la carga con el primer descarte, arrancar con el libro vacío, `reload_rewards` sin efecto,
  guardar aunque se pierdan asociaciones y no absolutizar la ruta.
- No se probó en Windows (ni la compilación de `bundled` con MSVC ni la CI de Windows), ni con una plataforma
  real: no se canjeó ninguna recompensa.

## Riesgos conocidos

- P39: `syon run` no dice por la consola si un canje tenía asociación (parte del parche 5 del plan). El
  `LogOverlay` escribe la alerta en `syon.log` con nivel `info` y la consola solo muestra `warn`. Además nada
  llama a `Engine::reload_rewards`: `run` lee las asociaciones solo al arrancar y `syon rewards` no avisa a un
  `run` en marcha.
- P40: el criterio de salida pide contrastar en vivo en Kick y en Twitch; no se hizo.
- P38: miniaturas, de F9.
- Un archivo con asociaciones inválidas bloquea `add` y `remove` hasta que se corrijan a mano en
  `rewards.sqlite3` (no hay comando para repararlas); es el precio de no perderlas en silencio.
- Una ruta del medio que no sea texto UTF-8 no se puede guardar (`save` falla con `Invalid`); la duración se
  guarda en milisegundos, con un mínimo de uno.
- Activar la función `cache` de `rusqlite` traería `foldhash` (Zlib) y haría fallar `cargo deny`; sería una
  decisión nueva.
- La fila de P37 (Copilot-V) dice que espera a P28 y P33, que ya están hechos; es su fila y no se tocó.

## Firma

Firmado: Claude-D · 2026-12-01 · base a381cca · P28 · concluido
