# WT-0.9.0_81: rediseño del overlay de chat (primera parte)

## Contexto

Primer parche del [diseño 021](../designs/021-overlay-de-chat.md), pedido por el autor.

## Cambios por capa

- Adaptador (`syon-overlay-http`): chat con tarjetas, color y etiqueta por rol, marca de plataforma,
  hora de llegada, menciones resaltadas, emotes grandes cuando van solos y modo `?demo=1`.
- Documentos: diseño 021 y estado.

## Parches

0001 reserva, 0002 diseño, 0003 página, 0004 este walkthrough.

## Archivos afectados

`crates/syon-overlay-http/src/pages.rs`, `pages/chat.{html,css,js}`, `docs/`.

## Verificación

- `rustfmt --check` sobre `pages.rs` y `node --check` sobre `chat.js`: correctos.
- `cargo clippy`, `cargo test`, `docs-check`, `arch-check` y `cargo xtask verify`: no ejecutado: lo ejecuta el autor.

## Riesgos conocidos

No se ha visto en OBS. Aún no hay avatares reales ni ajustes en la aplicación.

## Firma

Firmado: Claude-D · 2026-12-14 · base 9e56c0b · parches 0001 a 0004 · parcial: pruebas sin ejecutar y parches 2 a 4 del diseño 021, anotados en docs/estado.md
# WT-0.9.0_81: panel con cuenta, reproductor y paneles a elegir

## Contexto

El autor pidió mejorar el diseño del panel, poder añadir paneles desde arriba, y en concreto un reproductor
pequeño y la información del usuario con su logo.

## Cambios por capa

- `syon-platform-twitch`: `own_account` pregunta de quién es la sesión.
- `syon-engine`: `fetch_accounts` entrega nombre e id de las cuentas con sesión.
- `syon-ui`: paneles «Tu cuenta» (avatar, nombre y plataforma) y «Reproductor» (lo que suena, pausar y saltar);
  menú «Añadir panel» para ponerlos y quitarlos; cifras del resumen con icono; la disposición de partida llena las
  doce columnas.

En el panel, un widget que no está en `data/layouts/dashboard.toml` se entiende quitado. Quien ya hubiera movido
los paneles verá los dos nuevos al marcarlos en el menú o al restablecer la disposición.

## Verificación

`cargo fmt --check`, `cargo clippy -p syon-ui -p syon-engine -p syon-platform-twitch --all-targets -- -D warnings`,
`cargo xtask arch-check` y `cargo xtask docs-check`. No se ejecutaron pruebas ni se abrió la interfaz; la consulta
de la cuenta de Twitch no se probó contra Twitch.

Firmado: Claude-C · 2026-12-14 · base b924082 · parches 0001 y 0002 · parcial: falta verlo en la app (P111; se anotó como P106)
