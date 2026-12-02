# WT-0.6.0_06

## Contexto

Cierre de cinco pendientes que el autor decidió el 2026-12-01: P3, P16, P18, P21 y P24, más el cierre de P31 y P32,
cuyos cambios ya estaban en el historial (`8ebe83e` y `91b8e4c`). Son correcciones pequeñas e independientes de la
automatización de chat, los reintentos de reconexión y la lectura de `settings.toml`; el trabajo de F6 (P37)
solo se cruza con P24 (la lista de eventos de Kick) y con P18, porque F6 añadió la sección `[overlay]` mientras se
hacía este conjunto: se integró en la lectura por secciones (`overlay_section`) y la prueba de límites de
`[overlay]` de P37 comprueba ahora que la sección se descarta con aviso, en lugar de rechazar el archivo.

Base: `9b1c23a`. Siete parches.

## Cambios

**P16: *jitter* en la reconexión.** `Backoff::next_delay_jittered(unit)` resta a la espera hasta un 25 % según
`unit`, un valor entre 0 y 1 que pone quien llama; con 0 da la misma espera que `next_delay` y un valor fuera de
rango o NaN se trata como 0. `syon-app` sigue sin generar azar ni depender de `rand`: lo recibe. Los tres reintentos
(conector de Kick, identidad de Kick y conector de Twitch) pasan `rand::random()`, que esos crates ya usaban, así
que no hay dependencia nueva ni ADR. Las dos pruebas de reconexión que medían la espera exacta comprueban ahora el
rango con el peor caso del *jitter*.

**P3: hueco entre envíos.** El hueco de `platform_interval_seconds` se sigue ocupando al decidir, para que dos
decisiones seguidas no lo pasen a la vez mientras el primer envío está en vuelo. `ChatAutomation::release_send_slot`
lo devuelve cuando el envío falla, y solo si esa decisión sigue siendo la última de la plataforma. Los
enfriamientos por usuario y comando y por respuesta idéntica no se revierten.

**P24: eventos de Kick sin modelar.** `ChatroomClearEvent`, `PollUpdateEvent` y `PollDeleteEvent` se omiten con una
línea en `debug` (`NOT_MODELED_EVENTS` en `syon-platform-kick/src/events.rs`) en lugar de llegar como `Unknown` y
llenar la consola. Un evento realmente nuevo sigue llegando como `Unknown`.

**P18: una sección inválida no descarta todo el archivo (ADR-0028).** `SettingsStore::load` devuelve
`SettingsLoad { settings, warnings }`, como `RewardStore::load` con `RewardsLoad`. Cada sección (`logging`, `kick`,
`twitch`, `chat`, `tts` y `overlay`) se lee entera o no se lee: si falla, usa sus valores por defecto y deja un aviso que nombra
la sección y la clave. El TOML mal formado, un archivo que no es UTF-8 y un `schema_version` ilegible siguen siendo
un error del archivo entero. Con secciones descartadas el engine deja el archivo donde está y lo copia como
`settings.toml.invalid` (`recover_sections`); si la copia falla, avisa y no escribe nada más. Cambia el puerto de
`syon-app`.

**P21: permisos en Windows.** Solo documentación: el README explica cómo comprobar quién puede leer
`credentials.toml` con `icacls` y el ADR-0012 deja escrito que SYON no restringe los permisos y por qué.

**P31 y P32.** Dados por cerrados por el autor; sus cambios ya están en el historial.

## Archivos afectados

- `crates/syon-app/src/{backoff,lib,settings_store}.rs`.
- `crates/syon-platform-kick/src/{connector,identity,events}.rs` y `crates/syon-platform-twitch/src/connector.rs`.
- `crates/syon-engine/src/{commands,engine,settings_loading}.rs` y las pruebas `tests/engine_recovery.rs` y
  `tests/engine_recovery_sections.rs` (nueva, su propio binario por el registro global).
- `crates/syon-storage-toml/src/{format,store}.rs`.
- `docs/adr/0028-*.md` (nuevo), `docs/adr/README.md`, `docs/adr/0010-arranque-del-engine.md`,
  `docs/adr/0012-almacen-de-credenciales.md`, `README.md`, `docs/estado.md` y este walkthrough.

## Verificación

- Clon limpio de `origin/master` (`9b1c23a`), con los parches aplicados con `git am` sin `-3` y su propio `target`,
  con los comandos de la CI: `cargo fmt --all --check`, `cargo check --workspace --locked`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`,
  `cargo xtask docs-check` y `cargo xtask arch-check`, todos en verde: **587 pruebas aprobadas, 0 fallidas y 1
  ignorada** en 42 binarios. `cargo deny check` del workspace (advisories, bans, licenses y sources en verde) y
  `cargo machete`, sin dependencias sin usar.
- Pruebas nuevas: 3 de `Backoff`, 2 de `release_send_slot`, 1 de los eventos omitidos de Kick, 2 de carga por
  secciones en `syon-storage-toml`, 3 unitarias de `recover_sections` y 1 de integración del engine. Las pruebas que
  esperaban un error del archivo ante un valor inválido comprueban ahora el aviso, la sección por defecto y que el
  archivo no se toca.
- En esta máquina se usó `SHERPA_ONNX_LIB_DIR` con la librería descargada a mano, porque el proxy no deja al
  `build.rs` de `sherpa-onnx-sys` descargarla; `cargo-machete` 0.9.1 y `cargo-deny` 0.21.0, porque las últimas
  versiones exigen un Rust más nuevo que el 1.91.1 del proyecto; y `CARGO_INCREMENTAL=0` por el disco.
- No se ejecutó `./validar.sh` entero ni los tres comandos del prototipo (`fmt`, `clippy` y `test` de
  `prototypes/kick-console`) ni `deny` del prototipo; no se hicieron mutaciones; no se probó en Windows ni con una
  plataforma real.

## Riesgos conocidos

- P18: quien llame a `load` y después a `save` con avisos pendientes sustituye las secciones descartadas por sus
  valores por defecto. Hoy nadie guarda en producción; la interfaz (F9) deberá enseñar los avisos y conservar el
  archivo original, como hace el engine.
- P18: el `[tts]` lo siguen tocando P41 y P42; una clave nueva de esa sección se valida dentro de la misma lectura de
  sección, sin cambios en `keep`. La sección `[overlay]` de F6 ya se lee así; otra sección nueva se añade con su
  propia función `*_section`.
- P24: cuando F6 traduzca las encuestas hay que quitar `PollUpdateEvent` y `PollDeleteEvent` de `NOT_MODELED_EVENTS`;
  si no, se seguirán omitiendo.
- P3: la mitad del pendiente (decidir qué hacer con el consumidor que espera cada envío en serie) no se miró ni se
  decidió y queda libre.
- P21: el comando `icacls` del README no se probó en Windows.
- P16: el *jitter* solo resta, hasta un 25 %: la espera nunca supera la del `Backoff` sin él.

## Firma

Firmado: Claude-sin-etiqueta · 2026-12-02 · base ddd6d4f · P3 (en parte), P16, P18, P21, P24, P31 y P32 · concluido
