# WT-0.9.0_06: puente de syon-ui con el engine y modelos (P70, parche 5 del plan)

## Contexto

Parche 5 del plan del [diseño 016](../designs/016-interfaz-gpui-kit.md) (secciones 2, 4 y 7): lo que une el engine con la
interfaz sin que se esperen. Base: `037a8a8`. No toca `app.rs`, `src/spike/` ni `crates/syon-engine/`.

## Cambios

- `crates/syon-ui/src/bridge.rs` (nuevo):
  - Consumidor `ui` del bus con cola de 1 024 eventos; el contador de perdidos suma lo que descarta el bus
    (`SubscriberStats`) y lo que descarta el canal hacia la interfaz (`BusLoad`).
  - Canal `UiSender`/`UiReceiver`: los eventos tienen cola acotada (2 048) y se descartan y cuentan al llenarse; el resto
    de mensajes (resultados de órdenes, estado) no se descartan.
  - `Wake` es la abstracción para despertar al hilo de dibujo; `Signal` la implementa con la biblioteca estándar y se
    espera con `await`, así que se prueba sin GPUI.
  - Hilos propios: `spawn_login` (`Engine::login` falla desde una tarea asíncrona), arranque y parada de plataformas,
    recarga de ajustes, catálogo de recompensas y envío de chat, todos por `EngineBridge`. Un hilo de estado lee cada
    250 ms conexiones, música y overlays y envía solo lo que cambió. El observador de recompensas anota la actividad.
  - `gpui_point::attach` es el único punto que nombra a GPUI: una tarea en el hilo principal que espera la señal, vacía
    el canal y aplica los mensajes a una entidad `UiState` (referencia débil).
- `crates/syon-ui/src/models.rs` (nuevo): `UiState` con chat (tope de 5 000, filtro, borrados), conexiones, ajustes,
  recompensas, música, overlays y `BusLoad`; `apply` dice si hay que redibujar. `OverlaysModel` implementa `Debug` a mano
  para no imprimir los tokens de las direcciones.
- `crates/syon-ui/src/lib.rs`: `pub mod bridge; pub mod models;`. `Cargo.toml` y `Cargo.lock`: `syon-domain` y `syon-app`.

## Archivos afectados

`crates/syon-ui/src/{bridge,models,lib}.rs`, `crates/syon-ui/Cargo.toml`, `Cargo.lock`, `docs/estado.md`,
`docs/pendientes-hechos.md`.

## Verificación

Ejecutado (Linux, Rust 1.100.1): `cargo fmt --all`, `cargo check -p syon-ui --locked` y
`cargo clippy -p syon-ui --all-targets --locked -- -D warnings`, en verde.

**No ejecutado:** `cargo test -p syon-ui` (unas 25 pruebas escritas de modelos, canal, señal, hilos y observador; clippy
las compiló, pero no se corrieron), `test --workspace`, `xtask docs-check`, `xtask arch-check`, `deny`, `machete` y
`xtask verify`. `gpui_point::attach` solo está comprobado por compilación.

## Decisiones y desviaciones

- `syon-ui` depende ahora de `syon-domain` y `syon-app` (permitido por `arch-check`, sin ejecutar): sin ellos no se
  nombran `Event`, `Platform` ni `Settings`.
- `bridge` y `models` son `pub mod`: con `mod` privado, `-D warnings` falla por código muerto hasta que las vistas (P65)
  los usen.
- El engine va en un `RwLock`: un inicio de sesión largo retrasa un `start_platforms` posterior, pero no a la interfaz
  (el hilo de estado usa `try_read`).
- La música se captura al arrancar el puente: si `[music]` se activa después, el modelo no la ve hasta reiniciar.

## Riesgos conocidos

- Las pruebas no se han ejecutado; pueden fallar por temporización (hilos con `park_timeout`).
- `attach` no se ha probado con una ventana real.

## Firma

Firmado: Claude-C · 2026-12-07 · base 037a8a8 · P70 hecho por lo hecho; faltan pruebas, `docs-check` y `arch-check`, que ejecuta el autor
