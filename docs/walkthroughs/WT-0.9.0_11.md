# WT-0.9.0_11 — Riel de iconos con conexiones e i18n de toda la interfaz

Agente: Claude-C. Estado: la corrección de `shell.rs` **la compiló el autor** (`cargo run -p syon ui` arrancó); el i18n va **sin compilar ni
probar**, a petición del autor, y lo verifica él.

## Contexto

Al aplicar los parches de P76 (riel de iconos), `cargo run -p syon ui` falló con E0432 (`crate::shell::Wiring`) y E0308 (`SpikeView::new` pedía
`Option<String>` y recibía `Engine`): P76 sustituyó `shell.rs` por una versión anterior a la pantalla de conexiones (WT-0.9.0_100). Después, el
autor pidió pasar todos los textos de la interfaz por `rust-i18n` (D5 del [diseño 016](../designs/016-interfaz-gpui-kit.md)). Entre medias el
autor cambió el chat (WT-0.9.0_12) y la barra lateral, así que el i18n se rehízo sobre ese código.

## Cambios por capa

- **Armazón** (`shell.rs`): recupera `Wiring`, el puente, la tarea de bombeo y la vista de conexiones dentro del riel de iconos; la vista de
  conexiones deja de repetir el título que ya dibuja la cabecera de la página. Las etiquetas del botón de plegar, el «Próximamente» y los nombres de
  grupo salen de `t!`.
- **Infraestructura** (`lib.rs`, `i18n.rs`, `build.rs`, `locales/es.yml`): `rust_i18n::i18n!("locales", fallback = "es")`, idioma fijado en
  `i18n::init()` justo después de `gpui_kit::init`, y `build.rs` con `rerun-if-changed=locales` porque el macro no avisa a Cargo. Una prueba recorre
  `src/` y comprueba que cada clave usada existe en el idioma por defecto.
- **Navegación** (`router.rs`): `title`, `group` y `blurb` pasan de `const fn` con `&'static str` a `fn` con `String`.
- **Pantallas**: `views/chat.rs` (destino de envío, desplegable, roles, mensaje borrado, contador, errores y etiquetas de accesibilidad),
  `views/connections.rs` (estados de conexión y de inicio de sesión, errores, credenciales ausentes y botones) y `app.rs` (aviso al cerrar).
- **Puente** (`bridge.rs`): el error del hilo del inicio de sesión y el resultado de cada canje.
- **Dependencias**: `rust-i18n =4.2.4` en `Cargo.toml` y `syon-ui`, con la entrada añadida a `Cargo.lock` a mano (ya estaba en el árbol por
  `gpui-component`), fila en `docs/deps.md` y [ADR-0039](../adr/0039-textos-de-la-interfaz-con-rust-i18n.md) (propuesto).

## Archivos afectados

`Cargo.toml`, `Cargo.lock`, `crates/syon-ui/{Cargo.toml, build.rs, README.md, locales/es.yml}`, `crates/syon-ui/src/{lib.rs, i18n.rs, app.rs, router.rs,
shell.rs, bridge.rs}`, `crates/syon-ui/src/views/{chat.rs, connections.rs}`, `docs/adr/0039-*.md`, `docs/adr/README.md`, `docs/deps.md`, `docs/estado.md` y
`docs/pendientes-hechos.md`.

## Verificación

- Compilada por el autor: la corrección de `shell.rs` (parches 0001 y 0002 de la entrega anterior).
- Comprobado en un crate aparte, con `rust-i18n =4.2.4` y Rust 1.100.1: YAML con claves anidadas y `_version: 1`, argumentos `%{nombre}`,
  respaldo al español y que una clave que falta se devuelve a sí misma.
- Con un script: las 66 claves usadas con `t!` en `syon-ui/src` existen en `es.yml` y no sobra ninguna.
- Formato con `rustfmt`. **No** se ejecutaron `cargo check`, `clippy`, las pruebas de `syon-ui`, `xtask docs-check`, `deny` ni `machete`.

## Riesgos

- Puede haber errores de compilación: se usaron las firmas de gpui-component 0.12.0 leídas del código (`impl Into<SharedString>` en las etiquetas),
  sin compilar. Si `PopupMenuItem::new` o algún `.label` no acepta `String`, basta `.into()` o `SharedString::from`.
- `Cargo.lock` se editó a mano; si `--locked` protesta, regenerarlo con `cargo check --workspace --offline` (nunca `cargo update`).
- El ADR-0039 está **propuesto**; lo acepta el autor.
- Solo hay español: la prueba de claves detecta las que faltan, no las que sobran ni las que faltan en otro idioma.
- Siguen en español los textos que vienen de otros crates (errores del engine y de las plataformas) y los `eprintln!` de arranque.
