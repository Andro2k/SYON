# WT-0.7.0_07

## Contexto

Parche 7 del plan del [diseño 011](../designs/011-musica-y-playlists.md) (F7, música), el reproductor, que el autor
mandó seguir mientras decide la licencia del cliente de YouTube (parche 5). No depende de YouTube: recibe los bytes
de una pista y los suena. Antes de escribirlo se hizo con `ffmpeg` el spike de D2 que el diseño dejaba para el
contraste en vivo.

Base: `1961f30`. Cuatro parches.

## Cambios

**Spike de D2** (fuera del repositorio, con `rodio` 0.23.0 y `symphonia-aac` más `symphonia-isomp4`, sobre audio
generado con `ffmpeg` 6.1 y leído desde un `Cursor<Arc<[u8]>>`).

- Se decodifican el AAC-LC en MP4 normal, en MP4 fragmentado y en MP4 fragmentado con `sidx`, como el audio DASH de
  YouTube, con las muestras y la duración esperadas. El fragmentado no informa de la duración total.
- Opus en WebM no se reconoce. HE-AAC (el nivel de 48 kbps) no se probó y `symphonia` 0.5 no lo soporta del todo.
- **No se probó con audio real de YouTube.**

**`syon-app`** (`crates/syon-app/src/music_player.rs`, nuevo): el puerto `MusicPlayer` y `TrackAudio`.

- `MusicPlayer::play` devuelve un futuro que se resuelve cuando la pista termina y que, al soltarlo, la corta; `pause`,
  `resume`, `set_volume`, `position` e `is_paused` actúan sobre la que suena. Volumen de 0 a 100.
- `TrackAudio` es el audio de una pista entero y en memoria, con bytes compartidos. `MusicPlayerError` distingue
  `NoDevice`, `Decode` y `Failed`.

**`syon-music-rodio`** (crate nuevo): `RodioMusicPlayer`.

- Decodifica desde memoria con un `Cursor`, sin archivos, y lo suena en el dispositivo por defecto en un hilo
  propio. Soltar el futuro corta la pista al instante, sin esperar al siguiente sondeo. Un audio que no se entiende
  da `Decode` antes de abrir el dispositivo; sin dispositivo, `NoDevice`.
- Las pruebas llevan dos audios de 0,3 s como texto hexadecimal, uno por contenedor, para no meter binarios en un
  parche.

**Dependencias y licencia.**

- [ADR-0031](../adr/0031-reproduccion-de-musica-con-rodio-y-symphonia.md), en estado `Propuesta`: las funciones
  `symphonia-aac` y `symphonia-isomp4` de `rodio`, que suman 14 paquetes externos a `Cargo.lock`.
- `deny.toml` admite **MPL-2.0**, la licencia de los seis crates `symphonia*`. Sin eso `cargo deny` falla. Es una
  licencia nueva en el proyecto (copyleft débil, por archivo), y por eso el ADR queda a la espera del autor.
- `docs/deps.md`, el comentario de `rodio` en `Cargo.toml` y la documentación de `syon-tts-rodio`.

**Documentación.** README del crate nuevo, ADR-0031 y su fila, `docs/deps.md` y `docs/estado.md` (P46 y P48).

**Desviaciones del diseño.** Ninguna. El diseño pedía un ADR para el parche 7 «si cambia las funciones de `rodio`»,
y las cambia.

## Parches

1. `0001-docs-estado-tomar-el-parche-7-de-p46-el-reproductor-de-musica.patch`: tomar el frente y reservar este
   walkthrough.
2. `0002-feat-app-puerto-musicplayer-y-trackaudio-para-la-musica-f7.patch`: el puerto.
3. `0003-feat-music-rodio-reproductor-de-musica-con-rodio-y-symphonia-adr-0031-f7.patch`: el adaptador, el ADR, la
   licencia y las dependencias.
4. `0004-docs-walkthrough-cerrar-el-parche-7-de-p46-con-wt-0-7-0-07.patch`: este walkthrough y el cierre del frente.

## Archivos afectados

- `crates/syon-app/src/music_player.rs` (nuevo) y `crates/syon-app/src/lib.rs`.
- `crates/syon-music-rodio/` (nuevo: `Cargo.toml`, `README.md`, `src/lib.rs`, `src/player.rs`, `src/fixtures.rs`).
- `Cargo.toml` (la dependencia por ruta y un comentario), `Cargo.lock`, `deny.toml` (solo MPL-2.0),
  `crates/syon-tts-rodio/src/lib.rs` y `crates/syon-tts-rodio/README.md` (solo una frase).
- `docs/adr/0031-reproduccion-de-musica-con-rodio-y-symphonia.md` (nuevo), `docs/adr/README.md` (solo su fila),
  `docs/deps.md`, `docs/estado.md` (mis filas, la de P46 y la de P48) y este walkthrough.

## Verificación

Base `1961f30`, clon limpio de `origin/master` con los cuatro parches aplicados con `git am` sin `-3` y su propio
`target`.

- `./validar.sh` en verde: `cargo fmt --all --check`, `cargo check --workspace --locked`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`,
  `cargo xtask docs-check`, `cargo xtask arch-check` (14 crates), `cargo deny check` sobre el workspace y sobre el
  prototipo y `cargo machete`. **732 pruebas aprobadas y 0 fallidas** (las 719 de antes y 13 nuevas: 3 del puerto y
  10 del adaptador).
- Lo que comprueban las pruebas del adaptador: que el AAC en MP4 normal y fragmentado se decodifica con 1 canal,
  22 050 Hz y la duración esperada; que el ruido, el vacío, una cabecera de WebM y un texto dan `Decode`; que un MP4
  cortado en cinco puntos no entra en pánico; que `play` da `Decode` sin necesitar dispositivo y que una pista válida
  a volumen 0 termina bien o dice `NoDevice`; y que los controles sin pista no hacen nada.
- `cargo deny check` pasa con `MPL-2.0` permitida; `bitflags` sale con dos versiones, un aviso.
- Entorno: Rust 1.91.1 de `apt`; `cargo-deny` 0.22.2 y `cargo-machete` 0.10.1 de sus versiones publicadas;
  `libasound2-dev` y `pkg-config` instalados, como en la CI. `SHERPA_ONNX_LIB_DIR` apunta a las bibliotecas de
  sherpa-onnx 2.0.3 bajadas con `curl`, con el mismo SHA-256 que fija la CI, porque el `build.rs` de
  `sherpa-onnx-sys` no valida el certificado del proxy de este entorno.
- **No ejecutadas:** nada con un dispositivo de audio, porque este entorno no tiene tarjeta de sonido. Ni la
  pausa, ni la reanudación, ni el cambio de volumen, ni la posición, ni el corte al soltar el futuro se han oído: son
  código sin probar en vivo. Tampoco audio real de YouTube ni los comandos de la CI de Windows.

## Riesgos conocidos

- **El ADR-0031 está en `Propuesta`** y el parche ya usa lo que decide: sobre todo la licencia MPL-2.0 en
  `deny.toml` (P48). Si el autor no la admite, el reproductor tendría que cambiar de decodificador o de enfoque.
- Hay que oír el reproductor en Windows y en Linux: la espera final de 150 ms, la pausa, el volumen y el corte al
  saltar.
- Si YouTube no sirve AAC-LC a un invitado, este reproductor no abre lo que sirva (Opus en WebM). Se sabrá en el
  contraste en vivo.
- El parche 5 sigue esperando la decisión del autor sobre la licencia de Sonora. El parche 8 (`MusicService`) necesita
  el puerto `TrackSource`, que llega con el 5.

## Firma

Firmado: Claude-C · 2026-12-04 · base 1961f30 · parches 0001 a 0004 · concluido
