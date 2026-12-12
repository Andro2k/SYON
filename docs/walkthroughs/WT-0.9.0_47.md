# WT-0.9.0_47: pantalla de Música de syon-ui

## Contexto

El autor pidió implementar la interfaz de la música. El engine ya tenía el servicio (F7, [diseño 011](../designs/011-musica-y-playlists.md)) y
la fila «Música» de la barra lateral llevaba a un marcador; la interfaz solo conocía lo que suena, el volumen y cuántas
pistas esperan. Base: `f007b30` (`ui/design-system`). El contraste en vivo con YouTube sigue pendiente (P66, P97): la
pantalla maneja lo que el engine ya expone y no cambia cómo se consigue el audio.

## Cambios por capa

- **`syon-engine`**: `MusicHandle::delete_playlist` (el almacén ya podía; faltaba exponerlo) y `BlockingMusic`, que se
  obtiene con `Engine::music_blocking()`: hace de `MusicHandle` por `Deref` y añade `request_blocking` y
  `add_to_playlist_blocking`, las dos operaciones que consultan YouTube, esperando la respuesta. Así `syon-ui` no necesita
  nombrar `tokio` (`arch-check`).
- **`syon-ui`, modelo y puente**: `MusicModel` pasa de contar las pistas en espera a listarlas (`queue`). Nuevos
  `MusicLibrary` (playlists, la abierta y el aviso de la última orden), los mensajes `MusicLibrary` y `MusicFeedback` y las
  órdenes `music_pause`, `music_skip`, `music_set_volume`, `music_request`, `load_music_library`, `create_playlist`,
  `delete_playlist`, `add_to_playlist`, `remove_from_playlist` y `play_playlist`. Cada una corre en su hilo; las de
  playlists avisan cómo salieron y vuelven a leerlas.
- **`syon-ui`, vista** (`views/music.rs`): tarjeta de lo que suena con pausa, salto, volumen (control que no vuelve atrás
  mientras el engine confirma el valor soltado) y la última falla; tarjeta para pedir una pista por búsqueda o enlace; la
  cola con quién pidió cada pista; y las playlists (crear, abrir, añadir, quitar, reproducir al final o primero, borrar con
  confirmación). Sin `[music] enabled`, una tarjeta lo explica.
- **Textos**: `assets/i18n/es/music.ftl`.

## Archivos afectados

`crates/syon-engine/src/{engine,lib,music}.rs`, `crates/syon-ui/src/{bridge,models,shell}.rs`,
`crates/syon-ui/src/views/{mod,music}.rs`, `assets/i18n/es/music.ftl`, `docs/estado.md`.

## Verificación

- Revisión del código y de las firmas de `gpui-component` y `gpui-base` 0.13.0 contra su fuente; cruce de todas las
  claves de `t!` con `music.ftl` (ninguna falta ni sobra).
- Pruebas nuevas: la duración como reloj (`clock`) y la biblioteca del modelo.
- No ejecutado, lo ejecuta el autor: compilación, `cargo fmt`, `clippy -D warnings`, pruebas, `xtask docs-check`,
  `xtask arch-check` y revisión en pantalla. En el entorno donde se escribió no había `cargo`.

## Limitaciones

- No hay miniaturas ni barra de progreso: el engine no expone el tiempo transcurrido ni se descargan imágenes todavía.
- La cola no se puede reordenar ni vaciar desde la interfaz, porque `MusicHandle` no lo ofrece.
- Una pista pedida desde la interfaz cuenta como del streamer: no pasa por los límites por persona de la cola.
- La búsqueda y el audio dependen del contraste pendiente con YouTube (P66, P97).
