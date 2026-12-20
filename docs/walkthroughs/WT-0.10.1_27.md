# WT-0.10.1_27: importador de MiniKick (diseño 030, P136)

## Contexto

El autor pidió implementar el [diseño 030](../designs/030-importar-configuracion-de-minikick.md) para recompensas, comandos
propios, comandos integrados y temporizadores. Claude-B dejó hechos tres parches de código (`5e9a664`, `cda0d36`, `a793df0`) y, a
petición del autor, Claude-C completó la sección de Ajustes y el cierre. Base de esta entrega: `a793df0`.

## Cambios por capa

- **`syon-app`** (Claude-B): `ImportPlan`, `ImportOptions`, `ImportOutcome` y las reglas de fusión (`apply_import`,
  `preview_import`).
- **`syon-import-minikick`** (Claude-B): lector del respaldo JSON y mapeo, con la categoría de temporizadores sobre
  `ChatTimer`.
- **`syon-engine` y `syon`** (Claude-B): `read_minikick`, `preview_files` e `import_files` (con copia
  `settings.toml.antes-de-importar`) y el comando `syon import minikick`.
- **`syon-ui`** (Claude-C): `ImportAccess` en el puente (ruta de `settings.toml` y almacén de recompensas, para trabajar fuera
  del hilo de dibujo); `views/import.rs`, un grupo nuevo «Importar de MiniKick» en la página General de Ajustes; `import_edit.rs`,
  lógica pura (qué casilla es cada categoría y si hay algo que aplicar); textos en `assets/i18n/es/import.ftl`.

## La sección de Ajustes

Elegir respaldo (selector de archivos) → lectura y cuenta en segundo plano → vista previa con una casilla por categoría y lo que
se añade, sustituye y omite en cada una, la opción de sustituir lo existente, las recompensas con medios que no existen en este
equipo, lo que no entra, lo que se deja fuera y los avisos → «Importar» (desactivado si no cambiaría nada) → informe con la copia de
`settings.toml`. Tras aplicar se pide `reload_settings` al engine, que recarga también las recompensas.

## Archivos afectados (parches de Claude-C)

`crates/syon-ui/src/{bridge.rs,import_edit.rs,lib.rs}`, `crates/syon-ui/src/views/{import.rs,mod.rs,settings.rs}`,
`assets/i18n/es/import.ftl`, `docs/estado.md`, `docs/frentes-hechos.md`, `docs/pendientes-hechos.md` y este walkthrough.

## Verificación

- `import_edit.rs`: 4 pruebas en verde, ejecutadas en un crate aparte que incluye el archivo (no depende de GPUI).
- `cargo fmt --all`: sin cambios pendientes.
- **No se pudo compilar `syon-ui`** en el entorno de la IA (GPUI y el `build.rs` de `sherpa-onnx-sys`), así que `views/import.rs`,
  el puente y el grupo de Ajustes se escribieron copiando los patrones de `views/timers.rs`, `views/reports.rs` y
  `views/webhooks.rs`, sin comprobarlos con el compilador. Queda como P140.
- `cargo xtask verify`, `deny`, `machete`, `docs-check` y `arch-check`: no ejecutados (`verify` lo ejecuta el autor).

## Riesgos conocidos

- Lo más probable al compilar son diferencias pequeñas de tipos en `views/import.rs` (`PathPromptOptions`, los bordes de
  `cx.spawn` con `background_executor`, `Disableable` en `Checkbox`).
- Si el engine no puede recargar tras aplicar, la sección lo dice y pide reiniciar SYON; lo escrito en disco ya está guardado.
- El diseño 030 sigue `Aceptado`: pasarlo a «Cerrado» queda en manos del autor tras probarlo con un respaldo real.

## Pendiente

P140: compilar y probar la sección de Ajustes con un respaldo real de MiniKick.

## Firma

Firmado: Claude-C · 2026-12-20 · base a793df0 · parches 0001 a 0003 · parcial: sin compilar `syon-ui` (P140)
