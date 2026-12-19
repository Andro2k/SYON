# WT-0.10.1_17: botón «Reportar» en el Registro

## Contexto

Resto de P127 (reportes, [diseño 019](../designs/019-registro-y-reportes.md)): desde una línea del Registro, abrir la pantalla de
Reportes con esa línea ya incluida. Base: `0f9978b` (`ui/design-system`; parche 0001 original sobre `7486363`, renumerado de `WT-0.10.1_16` a `WT-0.10.1_17` al aplicar).

## Parches

- `bb89a26`: `feat(ui): botón «Reportar» en el Registro` (Claude-C).
- `f3bcfbd`: `docs(walkthrough): cerrar el botón «Reportar» del Registro (WT-0.10.1_17)` (Claude-C).
- `edff21e`: `test(ui): corregir esperado en la prueba de recorte de reports` (Gemini-C; el salto de línea en `"ñ:\nááááá"` cuenta como carácter, así que `take(5)` devuelve `"ñ:\náá"`).

## Cambios por capa

- **`syon-ui` (`views/logs.rs`):** `LogsView` recibe el `WeakEntity<Shell>`, igual que el Panel. Botón «Reportar esta línea» junto a
  «Copiar», desactivado mientras no haya una entrada elegida. Al pulsarlo manda el texto de la entrada (`LogEntry::to_text`, el mismo
  que «Copiar») al armazón.
- **`syon-ui` (`shell.rs`):** `report_log_line` añade la línea a Reportes y cambia a esa pantalla.
- **`syon-ui` (`views/reports.rs`):** `add_log_line` pone la línea en la descripción tras «Línea del registro:» y a continuación de lo
  que ya hubiera escrito, sin pasar de `MAX_REPORT_DESCRIPTION_CHARS` ni partir un carácter (`with_log_line`, tres pruebas). Si el
  reporte estaba enviado empieza otro, si estaba en revisión vuelve a la edición y si se está armando, guardando o enviando no toca nada.
- **Textos:** `logs-report` y `reports-log-line-intro`.

## Decisiones

- El texto sale de la entrada elegida, no de todas las visibles: el botón es para reportar *esa* línea.
- «Incluir el registro de esta ejecución» sigue marcado por defecto, así que el reporte lleva la línea y su contexto.

## Archivos afectados

`crates/syon-ui/src/{shell.rs,views/logs.rs,views/reports.rs}`, `assets/i18n/es/{logs,reports}.ftl` y `docs/`.

## Verificación ejecutada

- `cargo fmt --all --check`: pasa.
- `cargo clippy -p syon-ui --all-targets -- -D warnings`: pasa sin advertencias (`TextareaState::set_value` compiló).
- `cargo test -p syon-ui`: 172/173 antes de `edff21e` (falló el esperado en `la_descripcion_no_pasa_del_maximo_ni_parte_un_caracter`); tras `edff21e`, `cargo test -p syon-ui --lib views::reports::tests` pasó 5/5.
- `cargo test -p syon-ui --locked` completo, `deny`, `machete` y `verify`: pendientes. Probar el botón en la app queda en P134.

## Riesgos conocidos

- Ninguno de compilación (`TextareaState::set_value` quedó resuelto). Falta comprobar en ejecución el cambio entre fases (`Sent`, `Review`, `Working`) al pulsar «Reportar esta línea» (P134).

## Firma

Firmado: Claude-C · 2026-12-19 · base 0f9978b · commits bb89a26, f3bcfbd y edff21e (ajuste de prueba y doc por Gemini-C) · parcial: falta probarlo en la app (P134)
