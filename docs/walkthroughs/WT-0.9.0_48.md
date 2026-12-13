# WT-0.9.0_48: pantalla de Música con carátulas, progreso, recientes y tendencias

## Contexto

El autor pidió que la pantalla de Música siguiera la estructura de una maqueta (carátula grande con título, artista,
barra de progreso y controles; «a continuación»; «reproducidas hace poco» en cuadrícula; «tendencias» con puesto) y que
las imágenes de las pistas se guardaran. Se acordó guardarlas como archivos en la caché, como los emotes
([ADR-0042](../adr/0042-imagenes-de-emotes-en-disco.md)), y no como BLOB en SQLite, para que la interfaz las dibuje
directamente desde la ruta. Base: `664fa37` (`ui/design-system`).

## Cambios por capa

- **`syon-app`**: puerto `CoverStore` y `is_trusted_cover_url` (solo `https` y solo `ytimg.com`, `googleusercontent.com` y
  `ggpht.com`, con sus subdominios). `MusicStore::top_tracks` y `TopTrack`; por defecto el ranking está vacío.
- **`syon-assets-http`**: `HttpCoverStore` baja la miniatura a `<caché>/covers/<id del vídeo>.<extensión>`, con las reglas
  de los emotes (sin redirecciones, tope de tamaño, archivo temporal que se renombra, formato comprobado por los
  primeros bytes). La descarga común sale de `HttpImageStore` a `download_bytes`.
- **`syon-storage-sqlite`**: `top_tracks` cuenta en `history` las veces que sonó cada pista, sin las que fallaron, con
  los datos de la última vez; empata por la más reciente.
- **`syon-engine`**: `Engine::fetch_cover_image` (carátula por `VideoId` y URL, sin bloquear), `NowPlayingInfo::position`
  (redondeada a segundos para no redibujar más de una vez por segundo) y `MusicHandle::recent_tracks` y `top_tracks`.
- **`syon-ui`, modelo y puente**: `CoversModel` (una petición por pista y sesión, solo si tiene miniatura),
  `MusicHistoryData`, los mensajes `MusicHistory` y `Cover` y las órdenes `load_music_history`, `fetch_covers` y
  `music_enqueue`.
- **`syon-ui`, vista**: tarjeta de lo que suena con carátula de 128 px, título, artista, barra de progreso con tiempo
  transcurrido y total, controles y volumen, y «a continuación» con la primera pista de la cola; tarjeta de reproducidas
  hace poco (tocar una la vuelve a poner en la cola) y de tendencias con puesto y número de reproducciones. La cola
  muestra la carátula de cada pista. Las recientes y el ranking se leen al abrir y cada vez que cambia la pista.

## Archivos afectados

`crates/syon-app/src/{cover_store,lib,music_store}.rs`, `crates/syon-assets-http/src/{covers,lib,store,test_support}.rs`,
`crates/syon-storage-sqlite/src/music.rs`, `crates/syon-engine/src/{engine,images,music}.rs`,
`crates/syon-ui/src/{bridge,models}.rs`, `crates/syon-ui/src/views/music.rs`, `assets/i18n/es/music.ftl`,
`docs/estado.md`.

## Verificación

- Revisión del código y de las firmas de `gpui-component` y `gpui-base` 0.13.0 contra su fuente; cruce de las claves de
  `t!` con `music.ftl` (ninguna falta ni sobra).
- Pruebas nuevas: `is_trusted_cover_url` (dos), `HttpCoverStore` (cuatro: baja y guarda, reutiliza la caché, rechaza lo que
  no es imagen y no hace red con direcciones no permitidas), `top_tracks` en SQLite y `CoversModel` en el modelo.
- No ejecutado, lo ejecuta el autor: compilación, `cargo fmt`, `clippy -D warnings`, pruebas, `xtask docs-check`,
  `xtask arch-check` y revisión en pantalla. En el entorno donde se escribió no había `cargo`.

## Limitaciones

- Las tendencias cuentan sobre el historial, que conserva las últimas 100 pistas (`HISTORY_LIMIT`), no sobre toda la vida.
- Las carátulas no se borran de la caché: ocupan unas decenas de KB por pista.
- No hay corazón (favoritos) ni «pista anterior»: el engine no los tiene.
- La barra de progreso no se puede arrastrar: el reproductor no expone un salto a una posición.
- La carátula de una pista con miniatura de otro dominio se queda con el recuadro de la nota.
