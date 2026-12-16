# WT-0.9.0_91: proveedor criptográfico al arrancar y música activada en caliente

## Contexto

Tras añadir la voz de Edge, `rustls` quedó con dos proveedores (`aws-lc-rs` y `ring`) y la prueba de Kick que abre un WSS
entraba en pánico. Se arregló instalando el proveedor dentro del conector de Kick, pero el de Twitch y la voz de Edge abren
conexiones seguras igual y no pasan por ahí. Aparte, con la música apagada al arrancar, la pantalla no aparecía aunque se activara luego.

## Cambios

- `syon-engine`: `install_crypto_provider` instala `aws-lc-rs` al arrancar. Se conserva lo de Kick, que no estorba.
- `syon-ui`, puente: el hilo de estado pide el manejador de la música en cada paso. Antes guardaba el de la hora de arranque, que
  era `None` si estaba apagada, así que la pantalla nunca se enteraba de que se activaba.
- `syon-ui`, música: al pasar a estar disponible vuelve a pedir las playlists y el historial, que al crearse la pantalla habían
  recibido «desactivada», y deja de mostrar ese aviso.

## Verificación

`cargo fmt --check`, `cargo clippy -p syon-engine -p syon-ui --all-targets -- -D warnings`, `cargo xtask docs-check`, y las pruebas
`abrir_un_wss` de `syon-platform-kick` y `deja_un_proveedor` de `syon-engine`. No se abrió la interfaz ni se ejecutó el resto.

Firmado: Claude-C · 2026-12-15 · base 62cef20 · parches 0001 a 0003 · parcial: falta probarlo arrancando con la música apagada (P112)
