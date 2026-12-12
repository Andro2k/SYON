# WT-0.7.0_13

## Contexto

El contraste de F7 (P59 y P66) falló: con los perfiles de `profiles.rs`, ANDROID_VR respondió «confirma que no eres un
bot» (`LOGIN_REQUIRED`) e IOS dio direcciones que el servidor de audio rechazó. El autor eligió la opción B de P66 (un
cliente como el de Sonora) y pidió empezar por el tramo sin PO token, que es lo más barato. Al comparar con Sonora
(referencia de ideas, [ADR-0037](../adr/0037-motor-de-javascript-para-el-reproductor-incrustado.md); no se copió código)
salen tres diferencias: SYON no usaba los clientes que Sonora prueba sin token, no mandaba `visitorData` y pedía el audio
sin las cabeceras de un reproductor.

Base: `bad0b67`. Sin acceso a YouTube desde el entorno: **solo se probó con el servidor local**.

## Cambios

- **Perfiles** (`profiles.rs`): `PLAYER_CLIENTS` pasa a VISIONOS, IOS_PRODUCER y WEB_EMBEDDED_PLAYER, con las versiones
  de julio de 2026. Salen ANDROID_VR, TVHTML5, TVHTML5_SIMPLY_EMBEDDED_PLAYER e IOS.
- **Visitante** (`client.rs`, `parse.rs`): se pide a `youtube.com/sw.js_data`, se recuerda, y va en el contexto y en
  `X-Goog-Visitor-Id`. Si el reproductor responde `LOGIN_REQUIRED` con otro visitante, se adopta y se repite una vez. Un
  fallo no impide pedir el audio. El contexto añade `user` y `request`.
- **Cuerpo del reproductor:** `cpn` al azar (`RandomState`, sin dependencias nuevas) y `playbackContext`.
- **Audio:** `Origin`, `Referer` y `Accept-Encoding: identity`, y rangos de 1 MiB en lugar de 2.
- La búsqueda no cambia. No hay dependencias nuevas ni cambios de API pública.

## Parches

0001 reserva el frente; 0002 perfiles; 0003 visitante; 0004 cuerpo del reproductor; 0005 cabeceras de audio y rangos;
0006 este cierre.

## Archivos afectados

`crates/syon-music-youtube/` (`src/profiles.rs`, `src/client.rs`, `src/parse.rs`, `README.md`),
`docs/designs/011-musica-y-playlists.md` (nota en D5), `docs/estado.md` y este walkthrough.

## Verificación

Ejecutado: `cargo fmt --all --check`, `cargo clippy -p syon-music-youtube --all-targets --locked -- -D warnings`,
`cargo test -p syon-music-youtube --locked` (84 pruebas), `cargo xtask docs-check` y `cargo xtask arch-check`.
No ejecutado: `cargo xtask verify`, `cargo deny` y `cargo machete` (lo ejecuta el autor; no hay dependencias nuevas).

## Riesgos conocidos

- Los perfiles, el `cpn`, el `playbackContext` y las cabeceras imitan a Sonora: no se sabe si YouTube los exige ni si
  siguen sirviendo sin token. Si la IP está marcada como robot, nada de esto basta.
- Los rangos de 1 MiB duplican las peticiones por pista; es fácil de revertir (`CHUNK_BYTES`).
- El cliente embebido sigue usando la lectura del script por texto, sin contrastar con un script real: es P97.

## Qué falta

Con los parches aplicados: `syon music play <consulta>` y copiar `syon.log`, que dice qué cliente sirvió el audio o por
qué ninguno (P66). Según eso, P97.

## Firma

Firmado: Claude-B · 2026-12-11 · base bad0b67 · parches 0001 a 0006 · concluido
