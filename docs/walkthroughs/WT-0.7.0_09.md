# WT-0.7.0_09

## Contexto

Cierre del código de F7 (música) del [diseño 011](../designs/011-musica-y-playlists.md): los parches 5 y 8 a 11 del plan,
las playlists por línea de comandos que el diseño pide en su sección 8, el cierre del parche 13 y la licencia que el
autor eligió el 2026-12-04 (GPL-3.0-or-later). Quedan el parche 6, el contraste en vivo con YouTube y con audio (P59),
que este entorno no puede hacer, y el 12, el motor de JavaScript, que solo se haría si ese contraste lo pide.

Base: `d2236df`. Los parches 1 a 3 (licencia, puerto `TrackSource` y cliente de YouTube) ya los integró el autor
sobre `425dc0b` el 2026-12-05 y se vuelven a listar aquí porque son parte de este trabajo; los nueve parches de abajo
son los que siguen.

## Cambios

**Licencia** (ya integrada). `LICENSE` con el texto oficial de la GPL v3, `license = "GPL-3.0-or-later"` en
`[workspace.package]` heredado por cada crate y [ADR-0033](../adr/0033-licencia-gpl-3-0-or-later.md). La regla de
AGENTS.md sobre Sonora no cambia: se toman ideas, no código. P50 (los pesos OpenRAIL-M) sigue pendiente del autor.

**`syon-app`**.
- `TrackSource` y `TrackSourceError` (`music_source.rs`, ya integrado): buscar, consultar un vídeo y abrir el audio
  entero con un tope de bytes.
- `MusicQueue::restore` (devuelve a la cola lo guardado, con quien lo pidió y sin gastar enfriamientos) y
  `MusicQueue::enqueue_front` (pistas del streamer por delante de lo que espera). Una prueba cada una.
- `NowPlaying` suma `paused` y `requester` (`overlay.rs`).

**`syon-music-youtube`** (crate nuevo, ya integrado). Cliente de invitado de YouTube: búsqueda con el perfil web,
reproductor con el perfil de invitado, elección del AAC en MP4 con dirección directa, lectura por rangos de 2 MiB en
memoria con tres intentos por rango y renovación de la dirección si caduca, tope de bytes sobre lo anunciado y sobre
lo recibido, y una lista fija de hosts (`youtube.com` y `googlevideo.com` por `https`) aplicada a cada petición,
redirección y dirección de audio. Los nombres y versiones del cliente están solo en `profiles.rs`. 35 pruebas con un
servidor HTTP local, sin red, y una que comprueba que el código de producción no usa el sistema de archivos.

**`syon-overlay-http`**. El JSON de `now_playing` lleva `paused` y `requester`; la página `music` congela la barra
en pausa y muestra «pedida por …» con `textContent`; la política de contenido admite `https://i.ytimg.com` en
`img-src`, la misma clase de excepción que los CDN de emotes, anotada en el ADR-0026 y en el diseño 009.

**`syon-engine`**.
- `music.rs`: `MusicService`, un único trabajador que toma las pistas de una en una, las abre, las reproduce y publica
  en el overlay la pista, su pausa y quien la pidió; abre la siguiente por adelantado con la actual sonando; salta una
  pista que no se pudo abrir o reproducir y avisa a quien la pidió; guarda y recupera la cola y el volumen
  (`persist_queue`); la búsqueda repetida sale de la caché de 24 horas y el enfriamiento no se gasta si la búsqueda
  falla.
- Los comandos del chat (`sr`, `skip`, `song`, `pause`, `resume`, `playlist`, `volume`, con los nombres de
  `[music.commands]`) con las mismas reglas que la automatización del chat: sin mensajes propios ni de origen
  dudoso, con los filtros de `[chat]`, y saltar, pausar, reanudar y cambiar el volumen solo para moderadores (los
  demás no reciben respuesta). Cada petición va en su tarea, hasta ocho a la vez, para que la red no frene el bus.
- `MusicHandle` (`Engine::music()` y `Engine::start_music()`): pedir, saltar, pausar, volumen y las playlists
  (`playlists`, `playlist_tracks`, `create_playlist`, `add_to_playlist`, `remove_from_playlist`, `play_playlist`).
- Ducking (D4): el TTS publica un canal «está hablando» y la música baja al 30 % de su volumen mientras vale
  verdadero y lo recupera 600 ms después; el volumen elegido no cambia.
- `paths.music_file()` (`music.sqlite3`); `filtered` y `until_stopped` pasan a `pub(crate)`.

**`syon`**. `syon music play <consulta>` pide la pista como el streamer, la reproduce y espera a que termine, con
código 1 si no se pudo; `syon music playlist list|create|add|remove|play` (`play` con `--first` para ponerla por
delante); `syon run` dice por la consola que la música está activada y con qué comando se pide.

**Documentación.** README de `syon-music-youtube`, del engine, del binario y del servidor de overlays,
`docs/deps.md`, la paridad (las dos filas de música), `docs/estado.md` (mis filas, P46 y el nuevo P59) y este
walkthrough.

## Desviaciones del diseño

- `syon music playlist list` acepta un nombre para ver las pistas numeradas, porque `remove` necesita las posiciones.
  El diseño solo decía `list`.
- `playlist` en el chat responde en mensajes de 8 posiciones como MiniKick, con un máximo de tres mensajes y un «Y N
  más».
- El ducking usa constantes (30 % y 600 ms), sin ajuste en `[music]`: añadirlo cambia el formato de
  `settings.toml`.
- Al encolar una playlist se saltan las pistas sin duración conocida y las que no caben; se cuentan en
  `PlaylistPlay::skipped`.
- `syon music play` y `syon music playlist play` terminan con error según cómo acabó **la última** pista, no cada
  una.

## Parches

1. `0001-feat-overlay-a-adir-pausa-y-solicitante-a-NowPlaying.patch`: la página `music` y el JSON de `now_playing` con `paused` y `requester`, y `i.ytimg.com` en `img-src` (ADR-0026).
2. `0002-feat-app-permitir-restaurar-la-cola-de-m-sica-guarda.patch`: `MusicQueue::restore`.
3. `0003-feat-engine-a-adir-el-servicio-de-m-sica-con-la-cola.patch`: `MusicService`: cola, reproducción, precarga, persistencia, comandos del chat y respuestas.
4. `0004-feat-syon-a-adir-syon-music-y-avisar-de-la-m-sica-en.patch`: `syon music play` y la línea de `run`.
5. `0005-feat-engine-bajar-la-m-sica-mientras-habla-la-voz-du.patch`: el ducking con la voz (D4).
6. `0006-feat-app-permitir-poner-pistas-del-streamer-al-frent.patch`: `MusicQueue::enqueue_front`.
7. `0007-feat-engine-gestionar-playlists-desde-MusicHandle.patch`: las operaciones de playlists de `MusicHandle`.
8. `0008-feat-syon-a-adir-syon-music-playlist-para-gestionar-.patch`: `syon music playlist list|create|add|remove|play`.
9. `0009-docs-estado-cerrar-el-c-digo-de-F7-con-WT-0.7.0_09-y.patch`: este walkthrough, `docs/estado.md` (con P59) y la paridad.

## Archivos afectados

Los de la fila de este trabajo en `docs/estado.md`.

## Verificación

Base `d2236df`, clon limpio de `origin/master` con los nueve parches aplicados con `git am` sin `-3` y su propio
`target`. La verificación se hizo antes de rellenar los datos de este walkthrough y de corregir el mensaje del último
commit, que solo cambian documentación.

- `cargo xtask verify` en verde: formato, `cargo check`, `clippy -D warnings`, pruebas, `docs-check` y `arch-check`
  (el comando que sustituye a `validar.sh`, retirado en [WT-0.8.0_02](WT-0.8.0_02.md)).
- `cargo test --workspace --locked`: **941 pruebas aprobadas, 0 fallidas y 1 ignorada**. Las nuevas de este trabajo son 39
  del servicio de música (con fuente, reproductor, almacén y overlay falsos), 1 de la señal de voz, 2 de la cola, 3 del
  parser de la línea de comandos y 5 de las líneas del binario, más las del cliente de YouTube ya integradas (35).
- `cargo machete` 0.9.1: sin dependencias sin usar. (La 0.10.1 exige un Rust más nuevo que el 1.91.1 del proyecto.)
- Entorno: Rust 1.91.1 de conda-forge, con la información de depuración desactivada por falta de disco;
  `libasound2-dev` y `pkg-config` de `apt`; `SHERPA_ONNX_LIB_DIR` apunta a las bibliotecas de sherpa-onnx 2.0.3 bajadas
  con `curl` y con el SHA-256 que fija la CI, porque el `build.rs` de `sherpa-onnx-sys` no valida el certificado del
  proxy de este entorno.
- **No ejecutadas:** `cargo deny check`, porque `cargo-deny` 0.22.2 exige `rustc` 1.95 y este entorno tiene el 1.91.1.
  Tampoco nada con un dispositivo de audio ni con YouTube, ni los comandos de la CI de Windows. Esta serie no añade
  dependencias externas nuevas, pero la auditoría de licencias queda para la CI.

## Riesgos conocidos

- **Nada de esto se ha probado con YouTube real ni con un dispositivo de audio.** Los perfiles de cliente
  (ANDROID_VR y WEB) son valores de referencia; si YouTube ya no sirve direcciones directas de audio a un invitado, el
  chat recibe «esa pista no está disponible» y la salida es el motor de JavaScript (D10), que es el parche 12. El AAC
  de YouTube real no se ha decodificado con `rodio` ni `symphonia`.
- El envío de las respuestas al chat (`ChatHandle::send_async`) y la lectura del bus no tienen prueba de extremo a
  extremo: se prueba `respond` y `music_action`, no la tubería con una plataforma.
- En OBS no se ha visto la barra quieta en pausa, el «pedida por …» ni la miniatura de `i.ytimg.com`.
- Usar la API interna de YouTube sin permiso puede incumplir sus condiciones de servicio (ADR-0029).
- `syon-engine` depende ahora de `syon-music-youtube` y `syon-music-rodio` además de los de voz; la salida de audio de
  la voz y la de la música son dos reproductores independientes sobre el mismo dispositivo.

## Firma

Firmado: Claude-C · 2026-12-05 · base d2236df · parches 0001 a 0009 · concluido el código de F7; pendiente P59
