# WT-0.9.0_94 · Página de autorización y ventana al frente

Agente: Claude-C

## Contexto
Kick y Twitch respondían al callback con un HTML mínimo distinto en cada crate. El autor aprobó un
prototipo oscuro con partículas y el icono de la plataforma.

## Cambios por capa
- `syon-app`: `auth_page` compone una sola página (`auth_page.html`) para ambas plataformas.
- `syon-platform-kick` y `syon-platform-twitch`: usan esa página. Kick conserva la lectura del canal
  y el paso manual como script propio.
- `syon-ui`: tras un inicio de sesión nuevo se activa la ventana. No se registra `syon://`.

La página dice «Autorización completada», no «Cuenta conectada»: se envía antes de canjear el código.

## Verificación
- `cargo clippy` (`--all-targets`, `-D warnings`) y `cargo test --lib` de `syon-app` y los dos crates de
  plataforma, antes del último ajuste de identificadores en el script de Kick.
- `cargo fmt --check` sobre el resultado final.
- `syon-ui` **no se ha compilado**. Pendiente del autor: compilar, probar los dos inicios de sesión,
  el paso manual de Kick y que la ventana pase al frente en Windows, también minimizada.
