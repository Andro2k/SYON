# WT-0.10.1_02: controles del reproductor de Música y nueva rejilla

## Contexto

El autor pidió ampliar el reproductor de la pantalla de Música: botón de pista anterior (si no hay anterior, poner la
última que sonó), aleatorio, repetir o repetir una, y añadir a una playlist. Además, en «Reproducidas hace poco» un botón
de añadir a una playlist sin el texto de ayuda, y dejar la rejilla como en su captura. Base: `01024ea`.

## Cambios por capa

- **`syon-app`:** `MusicQueue` gana el modo aleatorio (`shuffle_next` lleva al frente una pista que elige quien lo usa,
  así el crate sigue sin dependencias externas), `RepeatMode` (`Off`, `All`, `One`), `repeat_finished`, `go_back` (pone al
  frente la última pista que sonó, sin contar las fallidas, y la quita del historial) y `discard_current`.
- **`syon-engine`:** `MusicHandle` suma `previous`, `shuffle`/`set_shuffle` y `repeat`/`set_repeat`. El trabajador deja
  elegida la siguiente al azar al empezar cada pista (la cola muestra la que sonará y la apertura por adelantado acierta),
  devuelve a la cola la pista que terminó si toca repetir y no guarda en el historial la pista que se deja con «anterior».
  Sin historial en esta ejecución, «anterior» usa el guardado; sin nada sonando, la última que sonó vuelve a sonar.
- **`syon-ui`:** `MusicModel` lleva `shuffle` y `repeat`; el puente suma `music_previous`, `music_set_shuffle` y
  `music_set_repeat`. En el reproductor: anterior, aleatorio (resaltado si está activo), repetir (icono de «repetir una» en
  ese modo) y el menú de playlists para lo que suena. Cada carátula reciente lleva su botón de playlist y se quita
  `music-click-to-queue`. `default_areas()` pasa a tres columnas de cuatro sobre 12 columnas y 16 filas: sonando ahora
  (8×5), pedir una pista (4×3) y tendencias (4×8) a la izquierda, recientes (4×11) en medio, cola (4×8) y playlists (4×8)
  a la derecha. Quien ya tenga una disposición guardada la ve igual hasta pulsar «Restablecer disposición».
- **`assets/i18n`:** textos de anterior, aleatorio y de los tres modos de repetir.

## Parches

0001 reserva el frente, 0002 la cola, 0003 el engine, 0004 la interfaz y 0005 este cierre.

## Archivos afectados

`crates/syon-app` (`music.rs`, `lib.rs`), `crates/syon-engine` (`music.rs`, `music/tests.rs`), `crates/syon-ui`
(`bridge.rs`, `models.rs`, `assets.rs`, `views/music.rs`), `assets/i18n/es/music.ftl` y `docs/`.

## Verificación

- Pruebas nuevas escritas, no ejecutadas: 5 en `syon-app` (aleatorio, repetir una, repetir la cola, modos y volver atrás
  con la cola llena) y 5 en `syon-engine` (anterior con y sin pista sonando, repetir una, repetir la cola y aleatorio).
- `cargo fmt --all --check`, `clippy`, `test`, `docs-check`, `arch-check`, `deny` y `machete`: no ejecutados: el entorno
  de este trabajo no tiene la cadena de Rust y las pruebas las ejecuta el autor.

## Riesgos conocidos

- No compilado ni visto en pantalla: los nombres de iconos (`SkipBack`, `Shuffle`, `Repeat`, `Repeat1`) salen del catálogo
  de `gpui-kit-assets` 0.13.0 y se registran en `ExtraIcons`.
- El aleatorio y repetir viven en memoria: se pierden al reiniciar SYON.
- Con «repetir la cola» la pista conserva a quien la pidió, así que cuenta para su límite de pistas en la cola.
- Con «anterior» varias veces seguidas se retrocede por el historial de esta ejecución; al agotarse, se repite la última
  guardada.

## Firma

Firmado: Claude-C · 2026-12-17 · base 01024ea · concluido
