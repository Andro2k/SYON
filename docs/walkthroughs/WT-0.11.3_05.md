# WT-0.11.3_05 · Acceso a YouTube en el Panel

## Contexto

«Plataformas» del Panel solo mostraba Kick y Twitch.

## Cambios por capa

- Interfaz: nueva fila de YouTube con su estado. «Conectar» usa el canal o enlace guardado; si no hay ninguno, abre
  Ajustes. Conectada, «Administrar conexión» abre Ajustes.

Línea propuesta para las notas de la 0.11.3: «YouTube aparece en Plataformas del Panel y se puede conectar desde ahí».

## Parches

0001 reserva en `docs/estado.md`, 0002 interfaz, 0003 este cierre.

## Archivos

- `crates/syon-ui/src/views/dashboard.rs`, `crates/syon-ui/src/shell.rs`
- `docs/estado.md`, `docs/frentes-hechos.md`

## Verificación

- `cargo fmt --all --check`, `cargo xtask docs-check` y `cargo xtask arch-check`.
- No ejecutado: `clippy`, pruebas y `verify`; los ejecuta el autor.

## Riesgos conocidos

- Sin compilar.
- Ajustes abre en «General»; hay que entrar en «Conexiones».
- El Panel todavía no cuenta los mensajes de YouTube.

## Firma

Firmado: Claude-B · 2026-12-31 · base b28441f · parches 0001 a 0003 · parcial: falta compilar y probar (anotado en docs/estado.md)
