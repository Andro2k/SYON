# WT-0.9.0_89: auditar la creación del motor de Edge y fijarla con una prueba

## Contexto

El instalador 0.10.0 se instalaba, pero SYON no abría: terminaba con el código 101 porque `EdgeTtsClient::new` exige
un runtime de Tokio y el hilo principal no corre dentro de él. El commit `4b437d9` lo arregló entrando en el runtime
dentro de `TtsService::with_adapters`. El autor pidió comprobar que ninguna otra ruta repita el error. Base: `071e0c0`.

## Auditoría

- `EdgeEngine::new` solo se llama en `with_adapters`.
- `with_adapters` es la única forma de crear un `TtsService` y la usan sus cuatro rutas en `engine.rs`: el arranque,
  `reconfigure`, `start_tts` (`syon tts`) y `preview_voice`. La de la vista previa (`preview_tts`) queda cubierta.
- `syon_tts_edge::voices()` solo se llama desde `list_system_voices`, dentro de `runtime.spawn`.

No hizo falta cambiar código de producción.

## Cambios

Una prueba en `syon-engine/src/tts.rs`, que crea el servicio de Edge desde un hilo sin runtime.

## Verificación

Solo `cargo fmt --all --check` y `cargo xtask docs-check`. **La prueba no se ha ejecutado ni compilado**: el autor
ejecuta las pruebas (`cargo test -p syon-engine crear_el_servicio_de_edge` y `cargo xtask verify`).

## Firma

Firmado: Claude-B · 2026-12-15 · base 071e0c0 · parches 0001 y 0002 · falta compilar y probar
