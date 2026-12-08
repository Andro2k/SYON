# ADR-0039: Textos de la interfaz con `rust-i18n`, español primero

- Estado: Reemplazada por [ADR-0040](0040-textos-de-la-interfaz-con-fluent.md): `rust-i18n` no tiene plurales
- Fecha: 2026-12-08

## Contexto

La decisión D5 del [diseño 016](../designs/016-interfaz-gpui-kit.md) fue empezar solo en español pero pasar los textos por
`rust-i18n` desde el principio, para añadir otro idioma sin tocar las vistas. Hasta ahora los textos estaban escritos en el
código de `syon-ui` (`router.rs`, `shell.rs`, `views/connections.rs`, `bridge.rs` y el spike). `rust-i18n` 4.2.4 ya está en
el árbol porque lo usa `gpui-component` (con sus propios textos), así que no entra ninguna licencia nueva.

## Decisión

- `syon-ui` depende directamente de `rust-i18n =4.2.4` (funciones por defecto).
- Los textos viven en `crates/syon-ui/locales/<idioma>.yml`, un archivo por idioma (`_version: 1`) con claves anidadas que
  el macro aplana con puntos (`nav.chat`). El español (`es.yml`) es el idioma por defecto y el de respaldo
  (`fallback = "es"`).
- `lib.rs` llama a `rust_i18n::i18n!("locales", fallback = "es")` y cada archivo usa `rust_i18n::t!`. El idioma activo se
  fija al abrir la ventana en `i18n::init()`.
- `crates/syon-ui/build.rs` imprime `cargo:rerun-if-changed=locales`: el macro lee los archivos al expandirse y no avisa a
  Cargo, así que sin esto un cambio en un `.yml` no recompila el crate.
- Una prueba recorre `src/` y comprueba que cada clave usada con `t!` existe en `es.yml`.
- Las claves van en minúsculas con puntos y guiones bajos; los parámetros, con `%{nombre}`.

## Alternativas

- Un `HashMap` propio con los textos: más código a mantener y sin respaldo por idioma.
- `fluent-rs`: más potente (plurales, géneros), pero es otra dependencia y otro formato; no hace falta todavía.
- Seguir con los textos en el código: obliga a tocar cada vista al añadir un idioma.

## Consecuencias

- Añadir un idioma es crear `locales/<idioma>.yml` y elegirlo en `i18n::init()` (más adelante, en los ajustes).
- Los textos que vienen de otros crates (errores del engine, de las plataformas) siguen en español: no son de `syon-ui`.
- La prueba de claves solo detecta claves que faltan, no las que sobran ni las que faltan en otro idioma; cuando haya un
  segundo idioma conviene añadir esa comparación.
- No se tradujeron los datos de muestra del spike (nombres y frases de los mensajes de prueba), que son contenido, no interfaz.
