# WT-0.9.0_16 — Reglas generales del chat en la pantalla de comandos

Agente: Claude-B. Estado: **sin compilar ni probar** (lo verifica el autor).

## Contexto

Segunda parte de la pantalla de comandos ([WT-0.9.0_15](WT-0.9.0_15.md)): prefijo, tiempos de espera y filtros.

## Cambios

- `syon-storage-toml`: `TomlSettingsStore::check` rechaza lo que la lectura descartaría.
- `syon-engine`: `save_chat_rules`; comparte el guardado con `save_commands`.
- `syon-ui`: `views/chat_rules.rs`, botón «Reglas generales» y `save_chat_rules` en el puente.

## Límites

Las frases se separan con `|`. Los usuarios ignorados por id no se muestran ni se cambian.

## Verificación

No se ejecutó `fmt`, `check`, `clippy` ni pruebas.
