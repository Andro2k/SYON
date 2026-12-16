# WT-0.9.0_85: rediseño del overlay de música (primera parte)

## Contexto

Primer parche del [diseño 023](../designs/023-overlay-de-musica.md), pedido por el autor.

## Cambios por capa

- Adaptador (`syon-overlay-http`): música con fondo de portada desenfocada, cuatro tamaños (`?layout=`),
  estado de reproducción y modo `?demo=1`.
- Interfaz: botón para copiar la dirección del overlay en Música y en cada tarjeta de Widgets.
- Corrección tras verla en OBS: el cuadrado ya no corta el título, se recortan las franjas negras de las miniaturas de YouTube y `?pos=` elige la esquina (por defecto arriba a la izquierda).
- Documentos: diseño 023 y estado.

## Parches

0001 reserva, 0002 diseño, 0003 página, 0004 este walkthrough, 0005 botones de copiar.

## Archivos afectados

`crates/syon-overlay-http/src/pages.rs`, `pages/music.{html,css,js}`, `syon-ui/src/views/{music,widgets}.rs`, `assets/i18n/es/music.ftl`, `docs/`.

## Verificación

- `rustfmt --check` sobre `pages.rs`: correcto.
- Compilación, clippy, pruebas, `docs-check`, `arch-check`, `cargo xtask verify` y OBS: no ejecutado: lo ejecuta el autor.

## Riesgos conocidos

El tamaño aún no se elige desde la aplicación (parche 2 del diseño 023). Sin ver en OBS.

## Firma

Firmado: Claude-D · 2026-12-15 · base 34f71eb · parches 0001 a 0004 · sin verificar; falta el selector de tamaño en la app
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
