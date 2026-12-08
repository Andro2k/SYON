# WT-0.9.0_15 — Pantalla de comandos de chat

Agente: Claude-B. Estado: **sin compilar ni probar** (lo verifica el autor).

## Contexto

Los comandos solo se podían cambiar editando `settings.toml`. El autor aprobó una primera versión limitada a los
comandos; el prefijo, los tiempos de espera y los filtros quedan fuera.

## Cambios

- `syon-app`: `check_command` y `check_commands` (`command_rules.rs`), las reglas que antes vivían en el lector TOML.
- `syon-storage-toml`: usa esas reglas.
- `syon-engine`: `Engine::save_commands` parte del archivo en disco, no escribe si hay errores y recarga al vuelo.
- `syon-ui`: entrada «Comandos», `views/commands.rs` (lista, diálogo, activar y borrar), `save_commands` en el puente.

## Límites

- Guardar reescribe `settings.toml` entero: se pierden los comentarios hechos a mano.
- La lista de comandos de la ventana sustituye a la del archivo; si se editó a mano sin recargar, esos cambios en los
  comandos se pierden.

## Verificación

APIs contrastadas con el código de GPUI Kit 0.12.0. No se ejecutó `fmt`, `check`, `clippy` ni pruebas.
