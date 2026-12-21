
# WT-0.10.1_40: el inglés en la interfaz y pruebas de paridad entre idiomas

## Contexto

La interfaz solo traía el español (D5 del [diseño 016](../designs/016-interfaz-gpui-kit.md): «solo español al empezar»), con los
textos en Fluent ([ADR-0040](../adr/0040-textos-de-la-interfaz-con-fluent.md)) y el selector de idioma de Ajustes ya hecho. El
autor pidió el 2026-12-20 añadir el inglés y preguntó si había una herramienta que avisara de claves i18n que faltan o sobran. Con
Fluent no hace falta una herramienta externa: las pruebas de `crates/syon-ui/src/i18n/` ya detectaban las claves usadas sin texto, y
este cambio las completa. Base: `68a8f6d` de `ui/design-system`.

Estado antes del cambio, comprobado con un recuento: 896 mensajes definidos en `assets/i18n/es/`, 896 claves usadas con `t!` y ninguna
sin pareja. No hay claves armadas en tiempo de ejecución.

## Cambios

- **Textos** (`assets/i18n/en/`): los 21 archivos `.ftl`, uno por cada de `es`, con las mismas 896 claves y las mismas variables.
  Los plurales usan las categorías `one` y `other` del inglés; las comillas «…» pasan a “…”; `Ajustes → Acerca de` pasa a
  `Settings → About`. Se conservan los nombres que no se traducen (SYON, Kick, Twitch, GIPHY, OBS, `!tts`, `settings.toml`).
- **Idiomas** (`i18n/language.rs`): variante `English` (carpeta `en`, etiqueta `en`, nombre «English») y `ALL` con los dos idiomas. El
  selector de Ajustes recorre `ALL`, así que no cambia. Dos comentarios que estaban fuera de sitio o desactualizados se corrigen.
- **Pruebas** (`i18n/mod.rs`):
  - cada idioma tiene exactamente las claves del español (ni faltan ni sobran);
  - cada mensaje usa las mismas variables en todos los idiomas;
  - toda clave definida en español la usa algún `t!` (las claves sin uso);
  - plurales y contador con descartados en inglés, pidiendo el idioma a `format` y no a `set`, porque el idioma activo es global y las
    pruebas corren en paralelo;
  - el buscador de claves (`keys_in`) encuentra también las llamadas que `rustfmt` parte en varias líneas. Antes las ignoraba, así que
    la prueba de claves usadas no revisaba esas llamadas.
- **Recursos** (`assets/README.md`): la fila de `i18n/` dice que hay `es` y `en`.

## Parches

Sobre `68a8f6d`:

1. `0001-docs-estado-reservar-frente-ingles.patch`: reserva del frente y de este walkthrough.
2. `0002-feat-ui-anadir-ingles-interfaz.patch`: `Language::English` y `assets/i18n/en/`.
3. `0003-test-ui-paridad-idiomas-claves-sin-uso.patch`: las pruebas de paridad y de claves sin uso.
4. `0004-docs-walkthrough-wt-0-10-1-40.patch`: este walkthrough y el cierre de la fila de `docs/estado.md`.

## Archivos afectados

`assets/i18n/en/*.ftl` (21 nuevos), `assets/README.md`, `crates/syon-ui/src/i18n/language.rs`, `crates/syon-ui/src/i18n/mod.rs`,
`docs/estado.md`, `docs/frentes-hechos.md`, `docs/walkthroughs/WT-0.10.1_40.md`.

## Verificación

No se pudo compilar `syon-ui` entero (arrastra GPUI y el repositorio pide `rustc` 1.100, que el entorno de la IA no tiene). Lo que sí se hizo:

- **Los 21 `.ftl` de `en`** se leyeron con el analizador de referencia de Fluent (`fluent.syntax`, en Python): 896 mensajes, sin
  entradas rotas, sin identificadores repetidos, mismas claves y mismas variables que `es`.
- **El módulo `i18n` completo** (`mod.rs` y `language.rs` tal como quedan, con `build.rs` y los `.ftl` reales) se compiló y probó en un
  crate aparte y temporal, fuera del workspace, con `rustc` 1.91.1, `fluent-bundle` 0.16 y `unic-langid` 0.9: **20 pruebas, 20 en verde**,
  incluidas las nuevas. El crate escaneó los `.rs` reales de `crates/syon-ui/src/` para las pruebas de claves usadas y sin uso. Ese crate
  no se entrega.
- **`rustfmt --edition 2024 --check`** sobre `mod.rs` y `language.rs`: sin diferencias.
- **`clippy -D warnings`** sobre ese mismo módulo (con las lints del workspace: `clippy::all`): sin avisos. Se ignoraron `dead_code`,
  `unused_imports` y `unused_macros`, que solo aparecen porque ese crate no incluye el resto de `syon-ui`.

- **`cargo xtask docs-check`** no se pudo ejecutar: el `xtask` pide `rustc` 1.100 y el entorno tiene 1.91. Se comprobó a mano lo que
  revisa sobre los documentos cambiados: ningún enlace relativo roto y el título del walkthrough coincide con su número.

**No ejecutado: lo ejecuta el autor** (regla de AGENTS.md y encargo): `cargo check`, `clippy` y `cargo test` de `syon-ui` completos,
`cargo xtask verify` y `docs-check`, `deny` y `machete`.

## Riesgos conocidos

- La traducción es de una IA: conviene que el autor la lea en la propia aplicación (Ajustes → Idioma → English) por si alguna frase
  queda larga en un botón o un diálogo.
- «Sistema» en el selector sigue dando el español, porque la aplicación no detecta el idioma del sistema.
- `voice-sample` (la frase de prueba de la voz) está en inglés para el idioma inglés, pero las voces locales se evaluaron en inglés y
  la licencia lo dice (`voice-license`); no se probó cómo suena cada motor con esa frase.

## Pendiente

Lo que sigue en español aunque la interfaz esté en inglés, que no es parte de este cambio y necesita decidir cómo llega el idioma a
cada componente:

- las páginas de los overlays (`crates/syon-overlay-http/src/pages/`: chat, recompensas, música y los widgets), que llevan sus textos
  dentro del HTML y el JavaScript;
- los mensajes de error de `syon-engine` y `syon-domain` que llegan a la pantalla (unos 46 literales);
- la detección del idioma del sistema para que «Sistema» elija el inglés cuando corresponda.

## Firma

Firmado: Claude-B · 2026-12-20 · base 68a8f6d · parches 0001 a 0004 · concluido
