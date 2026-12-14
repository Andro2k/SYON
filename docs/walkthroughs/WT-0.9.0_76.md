# WT-0.9.0_76: recordar la disposición de los widgets

## Contexto

El autor pidió conservar cómo deja los widgets de Música y del panel. Vivían solo en memoria.

## Cambios por capa

- `syon-app`: `WidgetPlacement` y el puerto `WidgetLayoutStore`.
- `syon-storage-toml`: `TomlWidgetLayoutStore`, un archivo por pantalla, escrito con temporal y renombrado.
- `syon-engine`: lee y guarda en `data/layouts/` (`music.toml`, `dashboard.toml`); un fallo solo se registra.
- `syon-ui`: `views/layout.rs` crea la rejilla con lo guardado y guarda al soltar un widget. Lo guardado se aplica
  sobre la disposición de partida, así que un widget nuevo o un mínimo distinto se respetan. «Restablecer
  disposición» borra el archivo.

No usa `settings.toml`: es estado de la ventana, no algo que se edite a mano.

## Verificación

`cargo fmt --check`, `cargo clippy -p syon-ui -p syon-engine -p syon-app -p syon-storage-toml --all-targets -- -D
warnings`, `cargo xtask arch-check`, `cargo xtask docs-check` y la prueba del almacén en `syon-storage-toml`. La
prueba de `views/layout.rs` compila pero no se ejecutó, y no se abrió la interfaz.

Firmado: Claude-C · 2026-12-14 · base ffbae3b · parches 0001 y 0002 · parcial: falta probarlo en la app (P102)
