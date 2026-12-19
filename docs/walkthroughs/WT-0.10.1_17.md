# WT-0.10.1_17: botón «Reportar» en el Registro

## Contexto

Resto de P127 (reportes, [diseño 019](../designs/019-registro-y-reportes.md)): desde una línea del Registro, abrir la pantalla de
Reportes con esa línea ya incluida. Base: `0f9978b` (`ui/design-system`; parche 0001 original sobre `7486363`, renumerado de `WT-0.10.1_16` a `WT-0.10.1_17` al aplicar).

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

## Verificación

- `cargo fmt --all --check`: pasa.
- `clippy`, `cargo check -p syon-ui`, `cargo test -p syon-ui`, `docs-check`, `arch-check`, `deny`, `machete`: no ejecutados: los ejecuta el
  autor (P134).

## Riesgos conocidos

- `TextareaState::set_value(texto, window, cx)` no se ha visto usado en el repositorio (sí el de `InputState`); es lo primero que puede no
  compilar. Si no existe, la alternativa es reconstruir el campo con el texto inicial en `fields`.

## Firma

Firmado: Claude-C · 2026-12-19 · base 0f9978b · parches 0001 y 0002 · parcial: falta compilar y probarlo (P134)
