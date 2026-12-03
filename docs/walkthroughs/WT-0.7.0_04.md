# WT-0.7.0_04

## Contexto

Parche 2 del plan del [diseño 011](../designs/011-musica-y-playlists.md) (F7, música): la lógica pura de música en
`syon-app`, aceptada en [WT-0.7.0_03](WT-0.7.0_03.md). Es la parte que no toca red, disco ni audio, así que se
prueba entera. Con ella empieza el código de F7.

Base: `1d49380`. Tres parches.

## Cambios

**`syon-app`** (`crates/syon-app/src/music.rs`, nuevo).

- `classify_music_query` reduce lo que escribe un espectador a `MusicQuery::Search` o `MusicQuery::Video(VideoId)`.
  Solo acepta enlaces `http` y `https` de los hosts de YouTube de la lista del diseño, sin usuario ni puerto, y de
  ellos conserva únicamente el identificador de once caracteres (`watch?v=`, `youtu.be/`, `shorts/`, `embed/` o
  `live/`). Rechaza cualquier otro enlace (`ForeignLink`), un enlace de YouTube que no apunta a un vídeo
  (`NoVideo`), el texto vacío, los caracteres de control y las búsquedas de más de 100 caracteres. `AC/DC` o
  `Mr. Brightside` siguen siendo búsquedas.
- `VideoId`, `Track` (solo datos), `Requester` y `QueueEntry` (la pista con quien la pidió, o sin nadie si es del
  streamer).
- `MusicQueue`: la cola con los límites del diseño (sitio, canciones por persona contando la que suena,
  enfriamiento y duración máxima), el historial en memoria con tope de 100 y el instante como argumento. Tiene
  `check_request` (comprobación previa, antes de buscar en la red), `enqueue` (repite todo, porque entre una cosa y
  otra pueden entrar más peticiones), `start_next`, `finish_current`, `peek_next`, `entry_at` y `positions_of`.
- `MusicSettings` y `MusicCommandNames` en `settings.rs`, apagados por defecto, y el campo `music` de `Settings`. La
  sección `[music]` del archivo llega en el parche 3.

**Documentación.**

- [`crates/syon-app/README.md`](../../crates/syon-app/README.md): los elementos nuevos.
- [Diseño 011](../designs/011-musica-y-playlists.md), sección 5: `Track` pasa a ser solo datos y quien pide va en
  `Requester`.
- [`docs/estado.md`](../estado.md): el frente de este parche (hecho) y P46.

**Desviaciones del diseño.**

- `Track` ya no lleva quién la pidió; lo lleva `QueueEntry`. Así las playlists, el historial y las búsquedas
  guardadas son solo datos y una pista del streamer es una entrada sin `Requester`.
- La identidad de quien pide es la plataforma más el identificador del autor y, si el evento no lo trae, el nombre
  sin distinguir mayúsculas. Una persona que cambia de nombre con el mismo identificador sigue siendo la misma.
- El enfriamiento se anota al aceptar la pista y no al empezar a resolverla; es lo que el diseño pedía («lo devuelve
  si la consulta falla») sin tener que devolver nada.
- Si el primer texto de una petición es un enlace, se usa ese y el resto se ignora (`!sr https://youtu.be/… porfa`).

## Parches

1. `0001-docs-estado-tomar-el-parche-2-de-p46-la-logica-pura-de-musica.patch`: tomar el frente y reservar este
   walkthrough.
2. `0002-feat-app-logica-pura-de-musica-con-consulta-cola-y-ajustes-f7.patch`: el código, sus pruebas y el README
   del crate.
3. `0003-docs-walkthrough-cerrar-el-parche-2-de-p46-con-wt-0-7-0-04.patch`: este walkthrough, el ajuste del diseño y
   el cierre del frente.

## Archivos afectados

- `crates/syon-app/src/music.rs` (nuevo), `crates/syon-app/src/settings.rs` (`MusicSettings`,
  `MusicCommandNames` y su campo), `crates/syon-app/src/lib.rs` y `crates/syon-app/README.md`.
- `docs/designs/011-musica-y-playlists.md` (solo la sección 5), `docs/estado.md` (mis filas y la de P46) y este
  walkthrough.

## Verificación

Base `1d49380`, clon limpio de `origin/master` con los tres parches aplicados con `git am` sin `-3` y su propio
`target`.

- `./validar.sh` en verde: `cargo fmt --all --check`, `cargo check --workspace --locked`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`,
  `cargo xtask docs-check`, `cargo xtask arch-check`, `cargo deny check` sobre el workspace y sobre el prototipo y
  `cargo machete`. **687 pruebas aprobadas y 0 fallidas** (las 651 de antes y 36 nuevas: 35 de música y 1 de
  ajustes).
- Las pruebas nuevas cubren, entre otras cosas: los enlaces de YouTube en todas sus formas, los que intentan
  colar otro host (`youtube.com.otro.com`, `youtube.com@otro.com`, con puerto, con esquema ajeno, con una letra
  cirílica parecida), la cola llena, el enfriamiento y lo que falta para que acabe, el límite por persona con la pista
  que suena, la duración justa y la pasada, que una petición fallida no gasta el enfriamiento, que dos que pasaron
  la comprobación previa no se cuelan las dos, el reloj que retrocede y el tope del historial.
- No se añade ninguna dependencia, así que `cargo deny` y `cargo machete` no cambian.
- Entorno: Rust 1.91.1 de `apt`; `cargo-deny` 0.22.2 y `cargo-machete` 0.10.1 de sus versiones publicadas.
  `SHERPA_ONNX_LIB_DIR` apunta a las bibliotecas de sherpa-onnx 2.0.3 bajadas con `curl`, con el mismo SHA-256 que fija
  la CI, porque el `build.rs` de `sherpa-onnx-sys` no valida el certificado del proxy de este entorno.
- **No ejecutadas:** los comandos de la CI de Windows. Nada de esto toca YouTube.

## Riesgos conocidos

- `classify_music_query` decide qué llega al cliente de YouTube: si deja pasar un host que no debe, el cliente lo
  rechazará de nuevo por su cuenta (diseño 011, sección 10), pero esa segunda defensa aún no existe.
- La comparación de hosts es exacta sobre una lista fija; un host nuevo de YouTube habría que añadirlo a mano.
- La cola vive en memoria: guardarla entre arranques (D7) es del parche 4.

## Firma

Firmado: Claude-C · 2026-12-03 · base 1d49380 · parches 0001 a 0003 · concluido
