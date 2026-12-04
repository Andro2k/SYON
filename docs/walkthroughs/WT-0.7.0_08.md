# WT-0.7.0_08: TUI interactiva tipo Antigravity CLI para `syon run`

## Contexto

Al ejecutar `cargo run -p syon` (`syon run`), la consola solo permitía enviar mensajes al chat y los eventos entrantes pisaban la línea que el usuario estaba escribiendo. Para probar el TTS, consultar las URLs de los overlays o gestionar recompensas hacía falta cerrar el proceso o abrir otra terminal (sin recargar el `Engine` vivo).

## Cambios

- **Documentación y decisiones**:
  - [ADR-0032](../adr/0032-tui-interactiva-con-ratatui-y-crossterm.md) (`ratatui = "0.30"` y `crossterm = "0.29"` exclusivamente en `crates/syon`).
  - [Diseño 013](../designs/013-cli-tui-interactiva.md) y su fila en el índice.
  - [docs/deps.md](../deps.md) actualizado con `ratatui`, `crossterm` y las features de `tokio` usadas por `syon` (`rt`, `signal`, `sync`, `time`, `macros`).
- **TUI interactiva en `crates/syon/src/tui/`**:
  - `state.rs`: estado del feed acotado (2000 líneas), scroll, buffer de entrada UTF-8, historial de entradas (`↑`/`↓`), índice de autocompletado y 3 pruebas unitarias.
  - `commands.rs`: catálogo de comandos `/` (`/help`, `/tts`, `/tts stop`, `/overlay urls`, `/overlay token --regenerate`, `/rewards list|add|remove`, `/status`, `/clear`, `/quit`), filtrado por prefijo, divisor de palabras con comillas, ejecución sobre el `Engine` vivo (con `Engine::reload_rewards()` en caliente y `/tts` asíncrono sin bloquear la UI) y 3 pruebas unitarias.
  - `ui.rs`: renderizado con `ratatui` (barra de estado superior, feed desplazable, cuadro de entrada fijo con cursor y menú emergente de autocompletado `/` al estilo Antigravity CLI).
  - `mod.rs`: detección de TTY (`is_tty()`), guarda RAII `TerminalGuard` para restaurar siempre la terminal, lector de teclado/redimensionado y bucle `tokio::select!`.
- **Integración**: `commands::run()` entra en `tui::run_tui(&mut engine)` cuando hay TTY y conserva la consola plana en tuberías/redirecciones.

## Archivos afectados

- `Cargo.toml`, `Cargo.lock`
- `crates/syon/Cargo.toml`
- `crates/syon/src/{main,commands,cli}.rs`
- `crates/syon/src/tui/{mod,commands,state,ui}.rs` (nuevos)
- `docs/adr/0032-tui-interactiva-con-ratatui-y-crossterm.md`, `docs/adr/README.md`
- `docs/designs/013-cli-tui-interactiva.md`, `docs/designs/README.md`
- `docs/deps.md`, `docs/estado.md`, `docs/walkthroughs/WT-0.7.0_08.md`

## Verificación

Ejecutado en Windows (Rust 1.91.1):

- `cargo fmt --all --check`: sin diferencias.
- `cargo check --workspace --locked`: pasa sin errores.
- `cargo machete .`: sin dependencias sin usar.
- `cargo deny --manifest-path Cargo.toml check`: `advisories ok, bans ok, licenses ok, sources ok`.

No ejecutado localmente por falta de `link.exe` (Visual Studio C++ Build Tools) en este entorno:

- `cargo test --workspace --locked` (incluidas las 6 pruebas unitarias nuevas de `tui::state` y `tui::commands`).
- `cargo clippy --workspace --all-targets --locked -- -D warnings`.
- `cargo xtask docs-check` y `cargo xtask arch-check`.
- Prueba manual en vivo de la TUI en terminal interactiva.

## Firma

Firmado: Antigravity-V · 2026-12-04 · base 731b106 · árbol de trabajo · parcial: falta ejecutar `cargo test`, `cargo clippy`, `cargo xtask` y contraste visual en un entorno con `link.exe`
