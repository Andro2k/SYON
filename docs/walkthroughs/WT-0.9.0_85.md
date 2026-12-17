# WT-0.9.0_85: panel con cuenta, reproductor y paneles a elegir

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
