# WT-0.10.1_17: botón «Reportar» en el Registro

## Contexto

Resto de P127 (reportes, [diseño 019](../designs/019-registro-y-reportes.md)): desde una línea del Registro, abrir la pantalla de
Reportes con esa línea ya incluida. Base: `0f9978b` (`ui/design-system`; parche 0001 original sobre `7486363`, renumerado de `WT-0.10.1_16` a `WT-0.10.1_17` al aplicar).

## Parches

- `bb89a26`: `feat(ui): botón «Reportar» en el Registro` (Claude-C).
- `f3bcfbd`: `docs(walkthrough): cerrar el botón «Reportar» del Registro (WT-0.10.1_17)` (Claude-C).
- `edff21e`: `test(ui): corregir esperado en la prueba de recorte de reports` (Gemini-C; el salto de línea en `"ñ:\nááááá"` cuenta como carácter, así que `take(5)` devuelve `"ñ:\náá"`).
- `06c3a55`: `fix(ui): diferir cambio de pantalla en LogsView::report` (Gemini-C; evita el pánico por reentrada en GPUI al salir de `LogsView` mediante `Shell::select` -> `show_current` -> `logs.set_active(false, cx)`, y devuelve `/// Título de un campo.` encima de `fn label` en `reports.rs`).

## Cambios por capa

- **`syon-ui` (`views/logs.rs`):** `LogsView` recibe el `WeakEntity<Shell>`, igual que el Panel. Botón «Reportar esta línea» junto a
  «Copiar», desactivado mientras no haya una entrada elegida. Al pulsarlo manda el texto de la entrada (`LogEntry::to_text`, el mismo
  que «Copiar») al armazón dentro de `window.defer` para soltar antes el préstamo de `LogsView` que mantiene `cx.listener`.
- **`syon-ui` (`shell.rs`):** `report_log_line` añade la línea a Reportes y cambia a esa pantalla.
- **`syon-ui` (`views/reports.rs`):** `add_log_line` pone la línea en la descripción tras «Línea del registro:» y a continuación de lo
  que ya hubiera escrito, sin pasar de `MAX_REPORT_DESCRIPTION_CHARS` ni partir un carácter (`with_log_line`, tres pruebas). Si el
  reporte estaba enviado empieza otro, si estaba en revisión vuelve a la edición y si se está armando, guardando o enviando no toca nada.
- **Textos:** `logs-report` y `reports-log-line-intro`.

## Decisiones

- El texto sale de la entrada elegida, no de todas las visibles: el botón es para reportar *esa* línea.
- «Incluir el registro de esta ejecución» sigue marcado por defecto, así que el reporte lleva la línea y su contexto.
- Se difiere con `window.defer` en lugar de `cx.defer_in`, porque `defer_in` volvería a prestar `LogsView` antes de ejecutar el closure.

## Archivos afectados

`crates/syon-ui/src/{shell.rs,views/logs.rs,views/reports.rs}`, `assets/i18n/es/{logs,reports}.ftl` y `docs/`.

## Verificación ejecutada

- `cargo fmt --all --check`: pasa.
- `cargo clippy -p syon-ui --all-targets --locked -- -D warnings`: pasa sin advertencias (`TextareaState::set_value` compiló).
- `cargo test -p syon-ui --locked`: pasa.
- `cargo xtask docs-check` y `cargo xtask arch-check`: pasan antes del commit de cierre.
- Prueba funcional en la app (Windows, `target\debug\syon.exe`): confirmada por el autor el 2026-12-19 tras el arreglo de `window.defer` (P134 cerrado).
- `cargo xtask verify`, `deny` y `machete`: no ejecutados en este cierre (los ejecuta el autor para la verificación completa del workspace).

## Riesgos conocidos

- Ninguno en este frente. La prueba integral de guardado y envío real de reportes sigue en P128 y P132.

## Firma

Firmado: Claude-C, Gemini-C · 2026-12-19 · base 0f9978b · commits bb89a26, f3bcfbd, edff21e y 06c3a55 · concluido (P134 cerrado)
