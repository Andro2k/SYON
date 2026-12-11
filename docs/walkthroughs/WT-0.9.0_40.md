# WT-0.9.0_40: diálogo de comandos con tokens, previsualización, roles múltiples y regex (P95)

## Contexto

El autor probó la pantalla de P94 y pidió mejorar el diálogo. Base: `e43901f` (rama `ui/design-system`).

## Cambios por capa

- **`syon-app`**: `ChatCommand` cambia `minimum_role` por `allowed_roles`, gana `pattern` y pierde `destinations`.
- **`syon-storage-toml`**: traduce `minimum_role` a `allowed_roles` e ignora `destinations`; al guardar escribe la forma nueva.
- **`syon-engine`**: coincidencia por nombre o por regex (dependencia `regex`), `check_pattern` y respuesta en el origen.
- **`syon-ui`**: nombre limpio, variables como tokens, previsualización, `Combobox` múltiple y regex resaltada.

## Archivos afectados

`Cargo.toml`, `Cargo.lock`, `crates/syon-app/src/{command_rules,settings}.rs`,
`crates/syon-storage-toml/src/{format,store}.rs`, `crates/syon-engine/{Cargo.toml,src/{commands,lib}.rs}`,
`crates/syon-ui/src/{models,toasts}.rs`, `crates/syon-ui/src/views/commands.rs`, `assets/i18n/es/commands.ftl`.

## Verificación

- `cargo fmt --all --check`.
- No ejecutado, lo ejecuta el autor: compilación, `clippy -D warnings`, pruebas, `xtask docs-check`, `xtask arch-check`,
  `deny`, `machete` y revisión en pantalla.
