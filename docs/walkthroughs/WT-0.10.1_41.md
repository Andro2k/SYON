
# WT-0.10.1_41: «Sistema» elige el idioma de la interfaz según el del sistema

## Contexto

Con el inglés disponible ([WT-0.10.1_40](WT-0.10.1_40.md)), la opción «Sistema» de Ajustes → Idioma seguía dando siempre el español, porque
`Language::from_setting` no sabía qué idioma tiene el sistema operativo. El autor pidió el 2026-12-20 seguir con esto, que quedó anotado
como pendiente en el WT-0.10.1_40. Base: `1c329be` de `ui/design-system`.

## Cambios

- **`i18n/language.rs`**: `from_setting("system")` lee la configuración regional con `sys_locale::get_locale()` y elige el idioma por su
  código, que es lo que va antes del primer `-`, `_`, `.` o `@` (`en-US`, `en_GB.UTF-8` y `es_EC` dan inglés, inglés y español). Sin
  coincidencia (`fr-FR`, `C`, `POSIX`, vacío o sin configuración regional) da el español. La configuración regional solo se consulta si el
  ajuste es «system»; el resto de la lógica (un código de idioma, o uno desconocido o vacío) no cambia. La parte comprobable está en
  `resolve`, que recibe la configuración regional como argumento.
- **Dependencia**: `sys-locale = "0.3"` en `Cargo.toml` y en `crates/syon-ui/Cargo.toml`. Ya estaba en `Cargo.lock` por GPUI, en la
  versión 0.3.2: en `Cargo.lock` solo se añade `"sys-locale"` a la lista de `syon-ui`, sin ningún crate nuevo. Fila nueva en
  `docs/deps.md`.
- **Documentación**: la línea de [ADR-0040](../adr/0040-textos-de-la-interfaz-con-fluent.md) que decía que no había selector ni detección
  se actualiza.

## Parches

Sobre `1c329be`:

1. `0001-docs-estado-reservar-frente-idioma-sistema.patch`: reserva del frente y de este walkthrough.
2. `0002-feat-ui-idioma-del-sistema.patch`: el código, la dependencia, `docs/deps.md` y la línea de ADR-0040.
3. `0003-docs-walkthrough-wt-0-10-1-41.patch`: este walkthrough y el cierre de la fila de `docs/estado.md`.

## Archivos afectados

`Cargo.toml`, `Cargo.lock`, `crates/syon-ui/Cargo.toml`, `crates/syon-ui/src/i18n/language.rs`, `docs/deps.md`,
`docs/adr/0040-textos-de-la-interfaz-con-fluent.md`, `docs/estado.md`, `docs/frentes-hechos.md`, `docs/walkthroughs/WT-0.10.1_41.md`.

## Verificación

No se pudo compilar `syon-ui` entero ni el workspace (el repositorio pide `rustc` 1.100 y el entorno de la IA tiene 1.91). Lo que sí se hizo:

- **El módulo `i18n` completo** (`mod.rs` y `language.rs` tal como quedan, con `build.rs` y los `.ftl` reales) se compiló y probó en un crate
  aparte y temporal, fuera del workspace, con `rustc` 1.91.1, `fluent-bundle` 0.16, `unic-langid` 0.9 y `sys-locale` 0.3: **23 pruebas, 23 en
  verde**, con las cuatro nuevas de `language.rs`. En ese crate `syon_app::UiSettings` es un sustituto mínimo que solo trae la constante
  `SYSTEM` (`"system"`), porque `syon-app` pide `rustc` 1.100; el crate no se entrega.
- **`rustfmt --edition 2024 --check`** sobre `language.rs`: sin diferencias. **`clippy -D warnings`** sobre ese módulo (lints del workspace,
  `clippy::all`): sin avisos, ignorando `dead_code`, `unused_imports` y `unused_macros`, que solo salen porque ese crate no incluye el resto de
  `syon-ui`.
- **`Cargo.lock`**: editado a mano (una línea). El crate y su versión ya estaban fijados; falta que el autor compruebe que
  `cargo check --workspace --locked` no pide reescribirlo.

**No ejecutado: lo ejecuta el autor** (regla de AGENTS.md y encargo): `cargo check`, `clippy` y `cargo test` de `syon-ui` completos, `cargo xtask
verify` y `docs-check`, `deny` y `machete`.

## Riesgos conocidos

- Se aplica al arrancar y al cambiar el ajuste, no en caliente: si el sistema cambia de idioma con SYON abierto, se nota al reiniciarlo o al
  volver a elegir «Sistema».
- No se probó en Windows ni en macOS cómo devuelve `sys-locale` la configuración regional; en Linux depende de `LC_ALL`, `LC_MESSAGES` y `LANG`.
  Un sistema sin ninguna de ellas, o en `C`, da el español.

## Pendiente

Sigue en español, aunque la interfaz esté en inglés, y necesita decidir cómo llega el idioma a cada componente:

- las páginas de los overlays (`crates/syon-overlay-http/src/pages/`);
- los mensajes de error de `syon-engine` y `syon-domain` que llegan a la pantalla (unos 46 literales).

## Firma

Firmado: Claude-B · 2026-12-20 · base 1c329be · parches 0001 a 0003 · concluido
