# WT-0.9.0_39: pantalla de comandos con barra de herramientas, filtros y diálogo por pestañas (P94)

## Contexto

La pantalla de comandos tenía una tabla corta, sin búsqueda ni filtros, y un panel de «Reglas generales» que el autor
descartó: el prefijo `!` no se cambia, las esperas son de cada comando, los filtros de usuarios y frases pertenecen al
chat y la ventana de mensajes repetidos no se configura. Base: `d6b1e04`.

## Cambios por capa

- **`syon-app`**: `ChatCommand.cooldown_seconds` (0 a `MAX_COMMAND_COOLDOWN_SECONDS`), validado en `check_commands`.
- **`syon-storage-toml`**: lee y escribe `cooldown_seconds`; si falta, usa `chat.command_cooldown_seconds`.
- **`syon-engine`**: cada comando aplica su espera. La espera de respuestas iguales no supera la del comando.
- **`syon-ui`**: `Toolbar`, filtros en `render_th`, columna de respuesta que ocupa el ancho libre y diálogo con `TabBar`,
  `Textarea`, `NumberInput` y `Select`. Se borran `views/chat_rules.rs` y `rules.ftl`.

## Archivos afectados

`crates/syon-app/src/{command_rules,lib,settings}.rs`, `crates/syon-storage-toml/src/{format,store}.rs`,
`crates/syon-engine/src/commands.rs`, `crates/syon-ui/src/{assets,models,toasts}.rs`,
`crates/syon-ui/src/views/{commands,mod}.rs`, `crates/syon-ui/README.md`, `assets/i18n/es/`.

## Verificación

- `cargo fmt --all --check`.
- No ejecutado, lo ejecuta el autor: compilación, `clippy -D warnings`, pruebas, `xtask docs-check`, `xtask arch-check`,
  `deny`, `machete` y revisión en pantalla.

## Pendiente

- Editar usuarios ignorados y frases desde el chat (mientras tanto, solo en `settings.toml`).
- Disparar comandos por expresión regular, como en MiniKick.
