# WT-0.9.0_17 — Textos de la interfaz con Fluent

Agente: Claude-C. Estado: el cargador y los `.ftl` se probaron en un crate aparte; `syon-ui` **no se compiló ni se probó**, a petición del
autor, y lo verifica él.

## Contexto

P77 dejó los textos en `rust-i18n`, que no tiene plurales (el chat decía «1 mensajes»). El autor señaló que Sonora usa archivos `.ftl`; se leyó
su crate `i18n` (`fluent-bundle 0.16`, un `build.rs` que incrusta `assets/i18n/<idioma>/*.ftl`, un `OnceLock` por idioma, `set_use_isolating(false)`,
macro `t!` con argumentos con nombre, respaldo al idioma por defecto y aviso único de clave ausente) y se replicó dentro de `syon-ui`. Mientras
tanto llegaron la pantalla de comandos y las reglas del chat, que también se pasaron.

## Cambios por capa

- **Cargador** (`src/i18n/mod.rs`, `src/i18n/language.rs`, `build.rs`): `FluentBundle` concurrente por idioma, `t!` que devuelve `String`, `Value` para los
  argumentos, `Language` con el español como idioma por defecto y de respaldo. El `build.rs` genera el registro de archivos con `include_str!`.
- **Textos** (`locales/es/{app,nav,chat,connections,commands,rules,bridge}.ftl`): 96 mensajes; los contadores del chat usan selectores de plural
  y concuerdan en singular y plural («1 mensaje · 2 antiguos descartados»).
- **Pantallas y puente**: `router.rs`, `shell.rs`, `app.rs`, `bridge.rs`, `views/chat.rs`, `views/connections.rs`, `views/commands.rs` y
  `views/chat_rules.rs` pasan de `rust_i18n::t!` a `crate::i18n::t!`, con claves de Fluent (`nav-chat`) y sin el `into_owned` de cada llamada.
- **Dependencias**: se quita `rust-i18n` de `syon-ui`; entran `fluent-bundle 0.16`, `unic-langid 0.9` (sin `macros`, que traía `proc-macro-hack`) y
  `log` (ya del workspace). `Cargo.lock` solo suma las entradas nuevas (`fluent-bundle`, `fluent-langneg`, `fluent-syntax`, `intl-memoizer`,
  `intl_pluralrules`, `self_cell`, `type-map`, `unic-langid` y `unic-langid-impl`) y quita `rust-i18n` de `syon-ui`.
- **Documentación**: [ADR-0040](../adr/0040-textos-de-la-interfaz-con-fluent.md) (propuesto) reemplaza al ADR-0039; `docs/deps.md`, el índice de ADR, D5 del
  diseño 016 y el README de `syon-ui`.

## Archivos afectados

`Cargo.toml`, `Cargo.lock`, `crates/syon-ui/{Cargo.toml, build.rs, README.md, locales/es/*.ftl}` (y se borra `locales/es.yml`),
`crates/syon-ui/src/{lib.rs, i18n/, app.rs, router.rs, shell.rs, bridge.rs}`, `crates/syon-ui/src/views/{chat.rs, connections.rs, commands.rs,
chat_rules.rs}`, `docs/adr/0039-*.md`, `docs/adr/0040-*.md`, `docs/adr/README.md`, `docs/deps.md`, `docs/designs/016-interfaz-gpui-kit.md`,
`docs/estado.md` y `docs/pendientes-hechos.md`.

## Verificación

- En un crate aparte (Rust 1.100.1, `fluent-bundle 0.16`) con el mismo `build.rs`, `src/i18n/` y los `locales/` finales: 9 pruebas del módulo en verde
  (lectura de los `.ftl` sin errores ni ids repetidos, mensajes con valor, claves usadas, plurales 0/1/2/5, contador compuesto, argumentos sin marcas de
  aislamiento y clave ausente). Ese crate solo tiene el módulo `i18n`, así que la prueba de claves usadas allí no ve las pantallas de `syon-ui`.
- Con un script: las 96 claves usadas con `t!` en `syon-ui/src` existen en los `.ftl` y no sobra ninguna (encontró un error de nombres en las acciones de
  conexiones, ya corregido).
- `Cargo.lock` valida con `cargo metadata --locked`; las licencias de las dependencias nuevas son MIT o Apache-2.0 (`self_cell` ofrece Apache-2.0 entre sus opciones).
- Formato con `rustfmt`. **No** se ejecutaron `cargo check` ni `clippy` de `syon-ui`, sus pruebas, `xtask docs-check`, `cargo deny` ni `machete`.

## Riesgos

- Puede haber errores de compilación en `syon-ui` (tipos de los argumentos de `t!`, `String` donde antes había `Cow`).
- `cargo deny` no se ejecutó: si avisa de algún crate nuevo, el candidato es `self_cell` por su doble licencia.
- Las llamadas a `t!` en constructores (marcador del campo del chat, por ejemplo) no seguirán un cambio de idioma en caliente; no hay selector todavía.
- El ADR-0040 está **propuesto**; lo acepta el autor.
- Siguen en español los textos de otros crates y los `eprintln!` de arranque.
