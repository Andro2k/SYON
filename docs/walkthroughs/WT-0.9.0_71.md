# WT-0.9.0_71: nombres de comando únicos

## Contexto

[Issue #17](https://github.com/Andro2k/SYON/issues/17). Las reglas de los comandos integrados y su editor ya las
entregó WT-0.9.0_68; faltaba impedir que un comando propio repitiera el nombre de uno integrado.

## Cambios por capa

- `syon-app`: `resolve_command_names` (`command_names.rs`) y `SettingsLoad::notices`.
- `syon-storage-toml`: la lectura resuelve los choques y `check` rechaza guardarlos.
- `syon-engine`: registra los cambios al arrancar.

El integrado conserva el nombre (decisión del autor). El comando propio se toma como `nombre_2` y pierde los alias
repetidos. Un integrado desactivado libera su nombre, igual que `!tts` sin `use_command`.

## Sin hacer del issue

- El esquema `[commands]` con `schema_version = 2`: las reglas siguen en `[[chat.builtins]]`.
- La limpieza de `music.commands` y `*_command`.

## Verificación

- `cargo fmt` y `cargo check --all-targets` de `syon-app` y `syon-storage-toml`.
- Sin ejecutar: pruebas, `xtask verify` y `xtask docs-check`.
