# Diseño 013: CLI interactiva tipo TUI para `syon run`

- Estado: Implementado
- Fase: Transversal (binario `syon`)
- Fecha: 2026-12-04

## Motivo

Al iniciar la aplicación con `syon` (`syon run`), el usuario solo podía enviar mensajes al chat y no podía probar el TTS, consultar las URLs de los overlays ni gestionar recompensas en caliente sin cerrar el proceso. Además, los eventos entrantes pisaban el texto escrito en `stdin`.

## Objetivo

Ofrecer en `syon run` una TUI interactiva (estilo Antigravity CLI) que permita:

1. Ver en tiempo real el feed de eventos y chat con scroll y sin pisar la entrada.
2. Ver una barra de estado con plataformas conectadas, estado del TTS y dirección de overlays.
3. Escribir mensajes de chat (`@kick`, `@twitch` o todas) o comandos `/` en una barra de entrada fija con historial (`↑`/`↓`) y edición de cursor.
4. Mostrar un menú emergente de autocompletado al escribir `/` con los comandos disponibles, su sintaxis y su descripción, navegable con `↑`/`↓` y completable con `Tab`.
5. Ejecutar comandos sobre el `Engine` vivo:
   - `/help`: mostrar ayuda de comandos.
   - `/tts <texto>` y `/tts stop`: sintetizar/reproducir una frase sin bloquear la TUI o detener la voz actual.
   - `/overlay urls` y `/overlay token --regenerate`: listar URLs con token o regenerarlo.
   - `/rewards list`, `/rewards add ...`, `/rewards edit ...` y `/rewards remove ...`: gestionar asociaciones en `rewards.sqlite3` y recargarlas en caliente con `Engine::reload_rewards()`. `edit` cambia solo lo indicado (`--media`, `--rename`, `--volume`, `--scale`, `--pos`/`--random`, `--duration`/`--no-duration`).
   - `/rewards available [kick|twitch]`: lista las recompensas de puntos que ya tiene el canal ([ADR-0034](../adr/0034-listado-de-recompensas-de-las-plataformas.md)); en `add`, `edit` y `remove` se escribe `#N` en lugar del título para usar la N-ésima de la última lista.
   - `/status`: resumir el estado de plataformas, TTS y overlays.
   - `/clear`: limpiar el feed visible.
   - `/quit` (o `/exit`): salir limpiamente deteniendo plataformas.

## Alcance y arquitectura

Todo el código de presentación vive en `crates/syon/src/tui/` (`mod.rs`, `commands.rs`, `state.rs`, `ui.rs`). `syon` actúa únicamente como cliente de `Engine`, usando sus manejadores (`ChatHandle`, `TtsHandle`, `reload_rewards`, `bus`, `connection_status`, `overlay_addr`) y `SqliteRewardStore`, sin añadir lógica de negocio al binario ni dependencias de TUI al resto de crates.

Si la terminal no es un TTY, `syon run` usa el modo de consola plano existente.

## Criterios de salida

- `syon` compila y pasa `cargo fmt`, `cargo clippy`, `cargo xtask docs-check`, `cargo xtask arch-check`, `cargo deny check` y `cargo machete`.
- Pruebas unitarias en `crates/syon` cubren el filtrado de autocompletado `/`, el parseo de comandos slash, la edición/historial del input y el estado del feed.
- La terminal se restaura limpiamente al salir con `/quit` o `Ctrl+C` mediante guarda `Drop`.
