# WT-0.7.0_06

## Contexto

Parches 3 y 4 del plan del [diseño 011](../designs/011-musica-y-playlists.md) (F7, música), que el autor delegó en
Claude-C ([WT-0.7.0_04](WT-0.7.0_04.md) cerró el parche 2). Los dos son persistencia, sin red ni audio: la sección
`[music]` de `settings.toml` y la base `music.sqlite3` con su puerto `MusicStore`. Con ellos, todo lo que el servicio
de música necesitará guardar ya tiene dónde vivir.

Base: `37bac68`, que ya trae el ADR-0030 y el diseño 012 de otro frente (P42, Supertonic-3). Ese frente reservó
WT-0.7.0_05 antes que este, así que este toma WT-0.7.0_06. Cuatro parches.

## Cambios

**`syon-storage-toml`** (parche 3).

- `format/music.rs` (nuevo): `[music]` y `[music.commands]`, con el patrón de `[overlay]`. Los números se leen como
  enteros y un valor fuera de rango nombra su clave. Rangos: volumen 0 a 100, cola 1 a 500, canciones por persona 1
  a 50, enfriamiento 0 a 3600 s, duración 1 a 120 minutos y pista 1 a 256 MB. Los nombres de los comandos son una
  palabra sin espacios y no se repiten entre sí sin distinguir mayúsculas.
- Ausente, la música queda apagada; un valor inválido descarta solo `[music]` con un aviso y no toca el archivo ni
  las demás secciones ([ADR-0028](../adr/0028-un-valor-invalido-descarta-solo-su-seccion.md)).

**`syon-app`** (parche 4): `music_store.rs` (nuevo), el puerto `MusicStore` y sus tipos.

- `Playlist` con nombre validado (recortado, de 1 a 50 caracteres y sin caracteres de control), `PlaylistSummary`,
  `MusicState` (volumen y cola) y `MusicStoreError`.
- Diez operaciones: estado, historial, playlists y búsquedas guardadas. Solo datos de pistas, nunca audio.

**`syon-storage-sqlite`** (parche 4): `music.rs` (nuevo), `SqliteMusicStore` sobre `music.sqlite3`.

- Como los otros almacenes: abre el archivo en cada operación, escribe en una transacción, comprueba la versión del
  esquema y no lee ni sobrescribe una base de una versión posterior.
- La cola y el volumen se guardan enteros; el historial conserva las 1000 pistas más recientes; las playlists
  distinguen su nombre sin mayúsculas y admiten hasta 500 pistas; la caché de búsquedas conserva las 500 más recientes
  y devuelve solo lo guardado desde un instante que pone quien la usa.
- Todo lo que lee de la base se valida (identificador de vídeo, duración, volumen, plataforma y resultado) y un
  error no copia el dato dañado.

**Documentación.** Los README de los tres crates, la descripción de `syon-storage-sqlite` y `docs/estado.md`.

**Desviaciones del diseño.** Ninguna. Dos decisiones que el diseño dejaba abiertas: los topes del historial, de las
playlists y de la caché (1000, 500 y 500), y que la antigüedad de una búsqueda guardada la decide quien la usa.

## Parches

1. `0001-docs-estado-tomar-los-parches-3-y-4-de-p46-music-del-toml-y-music-sqlite3.patch`: tomar el frente y reservar
   este walkthrough.
2. `0002-feat-storage-toml-leer-y-guardar-la-seccion-music-de-settings-toml-f7.patch`: el parche 3.
3. `0003-feat-storage-sqlite-music-sqlite3-y-el-puerto-musicstore-f7.patch`: el parche 4.
4. `0004-docs-walkthrough-cerrar-los-parches-3-y-4-de-p46-con-wt-0-7-0-06.patch`: este walkthrough y el cierre del
   frente.

## Archivos afectados

- `crates/syon-storage-toml/src/format.rs`, `crates/syon-storage-toml/src/format/music.rs` (nuevo),
  `crates/syon-storage-toml/src/store.rs` (solo pruebas) y `crates/syon-storage-toml/README.md`.
- `crates/syon-app/src/music_store.rs` (nuevo) y `crates/syon-app/src/lib.rs`.
- `crates/syon-storage-sqlite/src/music.rs` (nuevo), `crates/syon-storage-sqlite/src/lib.rs`,
  `crates/syon-storage-sqlite/Cargo.toml` (solo la descripción) y `crates/syon-storage-sqlite/README.md`.
- `docs/estado.md` (mis filas y la de P46) y este walkthrough.

## Verificación

Base `37bac68`, clon limpio de `origin/master` con los cuatro parches aplicados con `git am` sin `-3` y su propio
`target`.

- `./validar.sh` en verde: `cargo fmt --all --check`, `cargo check --workspace --locked`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`,
  `cargo xtask docs-check`, `cargo xtask arch-check`, `cargo deny check` sobre el workspace y sobre el prototipo y
  `cargo machete`. **719 pruebas aprobadas y 0 fallidas** (las 687 de antes y 32 nuevas: 5 de `[music]`, 4 de
  `MusicStore` y 23 de `SqliteMusicStore`).
- Las pruebas nuevas cubren, entre otras cosas: los bordes de cada rango de `[music]` y que una sección inválida no
  se aplica a medias ni afecta a las demás; la cola con pistas del streamer, con quien pide sin identificador y con
  texto que no es ASCII ni SQL; el historial más nuevo primero y su tope; playlists sin distinguir mayúsculas, que
  sustituir una no deja pistas sueltas y el rechazo de una de más de 500 pistas sin tocar la anterior; la caché de
  búsquedas, su antigüedad y su tope; una base de una versión posterior, un archivo que no es SQLite, que no se
  toca, y valores corruptos (identificador, volumen, plataforma y resultado) sin copiar el dato en el error.
- No se añade ninguna dependencia, así que `cargo deny` y `cargo machete` no cambian.
- Entorno: Rust 1.91.1 de `apt`; `cargo-deny` 0.22.2 y `cargo-machete` 0.10.1 de sus versiones publicadas.
  `SHERPA_ONNX_LIB_DIR` apunta a las bibliotecas de sherpa-onnx 2.0.3 bajadas con `curl`, con el mismo SHA-256 que fija
  la CI, porque el `build.rs` de `sherpa-onnx-sys` no valida el certificado del proxy de este entorno.
- **No ejecutadas:** los comandos de la CI de Windows. Nada de esto toca YouTube ni el audio.

## Riesgos conocidos

- Nadie llama todavía a `MusicStore` ni lee `[music]`: hasta el `MusicService` (parche 8) no hay efecto visible.
- La cola guarda a quien pidió (plataforma, identificador y nombre) en `music.sqlite3`, en el equipo del streamer,
  como ya hacen los chatters de los widgets.
- Los topes del historial, de las playlists y de la caché son constantes del adaptador, no ajustes.
- Antes del parche 5 (el cliente de YouTube) el autor debe decidir si quiere una separación más estricta de la
  licencia de Sonora (sección 10 del diseño). Mientras no responda, el siguiente parche que no depende de eso es el
  7 (el reproductor).

## Firma

Firmado: Claude-C · 2026-12-03 · base 37bac68 · parches 0001 a 0004 · concluido
