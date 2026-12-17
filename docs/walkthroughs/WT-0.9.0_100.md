# WT-0.9.0_100: pantalla de conexiones y puente conectado a la ventana (parche 7 del plan, parte de la interfaz)

> Se escribió como `WT-0.9.0_09`; el commit `2b95814` lo sobrescribió. Restaurado desde `66eaa32`.

## Contexto

Con el puente y los modelos hechos ([WT-0.9.0_06](WT-0.9.0_06.md)) y el armazón de la ventana
([WT-0.9.0_08](WT-0.9.0_08.md)), el autor pidió el 2026-12-07 seguir con las conexiones. Es la parte de interfaz del
parche 7 del [diseño 016](../designs/016-interfaz-gpui-kit.md); la del engine (volver a resolver la identidad de Kick
al cambiar de cuenta, P11) sigue siendo P71. Se hizo antes de la puerta del spike (P72) por petición del autor. Base:
`a8f5784`.

## Cambios

- `crates/syon-ui/src/app.rs`: crea el `EngineBridge` con una `Signal`, el `UiState` y la tarea de
  `bridge::gpui_point::attach`, y se lo entrega a la ventana en un `Wiring`. `run` pasa a recibir
  `PlatformCredentials`.
- `crates/syon-ui/src/shell.rs`: guarda el puente y la tarea mientras viva la ventana (al soltarse se detienen los
  hilos del puente y se libera el engine) y dibuja la pantalla de Conexiones en lugar del esqueleto.
- `crates/syon-ui/src/spike/mod.rs`: `SpikeView::new` recibe la dirección de los overlays en lugar del engine, que ahora
  guarda el puente.
- `crates/syon-ui/src/views/` (nuevo): `connections.rs` con la vista. Por plataforma: etiqueta de estado (desconectada,
  conectando, conectada, reconectando con el intento), línea del inicio de sesión, avisos o error del arranque, botón
  **Iniciar sesión** (deshabilitado sin credenciales o con otro inicio en marcha) y, mientras se espera, **Abrir en el
  navegador**. Arriba, **Conectar plataformas** y **Detener**. Los textos, colores y habilitaciones son funciones puras
  con seis pruebas.
- `crates/syon/src/commands.rs`: `syon ui` pasa `credentials::all()` a `syon_ui::run`.
- `crates/syon-ui/README.md`: la firma de `run`.

## Archivos afectados

`crates/syon-ui/src/{app,shell,lib}.rs`, `crates/syon-ui/src/spike/mod.rs`, `crates/syon-ui/src/views/{mod,connections}.rs`,
`crates/syon-ui/README.md`, `crates/syon/src/commands.rs`, `docs/estado.md`.

## Verificación

Ejecutado (Linux, Rust 1.100.1): `cargo fmt --all`, `cargo clippy -p syon-ui -p syon --all-targets --locked -- -D warnings`
en verde.

**No ejecutado:** las pruebas (las ejecuta el autor), `xtask docs-check`, `arch-check`, `deny`, `machete` y `xtask verify`.
**Nunca probada con una ventana:** los botones, la apertura del navegador, el cierre y la parada del puente al cerrar la
ventana. Es lo primero que debe mirar el autor.

## Decisiones y desviaciones

- `start_platforms` del engine arranca **todas** las plataformas activadas, así que hay un solo botón de conectar y no
  uno por plataforma. `syon ui` no conecta nada al abrir (como hasta ahora): la persona lo pide aquí.
- La pantalla no muestra la identidad de Kick: el engine no la expone y pedirla es P71.
- Las credenciales las resuelve el binario y se pasan a `run`; `syon-ui` no lee el entorno.
- El enlace de autorización no se escribe en pantalla, solo se abre con el botón.

## Riesgos conocidos

- Tras `Detener`, el estado de Twitch y de Kick vuelve a «Desconectada» por el sondeo de 250 ms, no al instante.
- Un inicio de sesión largo retiene el cerrojo de lectura del engine; un «Conectar» pedido durante ese tiempo espera.
- El estado «Sesión lista» no se borra al cerrar sesión: no hay botón de cerrar sesión (el engine no lo ofrece todavía).

## Firma

Firmado: Claude-C · 2026-12-07 · base a8f5784 · parche 7 (interfaz) hecho por lo hecho; sin probar con ventana; la identidad de Kick (P71) sigue abierta
