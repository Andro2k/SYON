# WT-0.9.0_96 · Desconectar borra las credenciales

Agente: Claude-C

## Contexto
«Desconectar» detenía el conector pero dejaba los tokens en `credentials.toml` y en memoria. La
siguiente conexión los reutilizaba sin pasar por el navegador y, si ya no valían, no había salida.

## Cambios por capa
- `syon-engine`: `forget_session` borra las credenciales y suelta el emisor, el catálogo y los tokens de
  Twitch. `KickSession` aborta al destruirse la identificación pendiente.
- `syon-platform-kick` y `syon-platform-twitch`: una renovación no guarda si la cuenta ya se desconectó.
- `syon-ui`: «Desconectar» llama a `forget_session` y actualiza la lista de cuentas.

No se revoca el token en la plataforma; solo se borra del equipo.

## Verificación
Solo `cargo fmt --check`. Sin compilar ni probar: queda a cargo del autor.
