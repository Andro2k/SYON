# WT-0.11.3_04 · Fotos de perfil de YouTube en el chat

## Contexto

El registro decía `avatares: no hay consulta de avatares para esa plataforma` con cada usuario de YouTube. Había dos
causas: YouTube no registraba ninguna consulta y el overlay no admitía el dominio de sus fotos.

## Cambios por capa

- `syon-platform-youtube`: lee la foto de cada mensaje y `YouTubeAvatars` la entrega por el puerto `AvatarDirectory`.
- `syon-engine`: registra esa consulta al arrancar YouTube.
- `syon-overlay-http`: la CSP y la página admiten `yt3.ggpht.com` y `yt4.ggpht.com`.

## Parches

1. `docs(estado): reservar las fotos de perfil de YouTube`
2. `fix(youtube): mostrar las fotos de perfil del chat`
3. `docs(walkthrough): cerrar las fotos de YouTube`

## Archivos

`syon-platform-youtube` (`avatars.rs`, `connector.rs`, `parse.rs`, `lib.rs`), `syon-engine/src/engine.rs`,
`syon-overlay-http` (`server.rs`, `server/tests.rs`, `pages/common.js`), `docs/estado.md`, `docs/frentes-hechos.md`,
`WT-0.11.3_03.md` (el autor confirmó que funciona) y este walkthrough.

## Verificación

- `cargo test` y `clippy --all-targets` de `syon-platform-youtube` y `syon-overlay-http`: sin fallos.
- `cargo fmt --all --check`, `cargo xtask docs-check` y `cargo xtask arch-check`: sin fallos.
- `syon-engine`: sin compilar, lo hace el autor. `cargo xtask verify`: no ejecutado, lo ejecuta el autor.

## Riesgos conocidos

Sin probar con un directo real. Solo se admiten fotos de `ggpht.com`.

Línea propuesta para las notas de la 0.11.3: «El chat muestra las fotos de perfil de YouTube».

## Firma

Firmado: Claude-C · 2026-12-31 · base 865464a · parches 0001 a 0003 · parcial: falta compilar el engine y probarlo (anotado en docs/estado.md)
