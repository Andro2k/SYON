# WT-0.7.0_01

## Contexto

Primer paso de F7 (música y playlists): el diseño 011. El autor eligió seguir con F7 el 2026-12-02, porque va a
cambiar el TTS, así que P41 y P42 dejan de ser lo prioritario. Esta tanda no toca código: deja por escrito qué hace
MiniKick, cómo encaja F7 en la arquitectura de SYON y qué decisiones necesita del autor antes de empezar.

Base: `31aa594`. Tres parches.

## Cambios

**Documentación.**

- [Diseño 011](../designs/011-musica-y-playlists.md), estado `Propuesta`. Resume lo leído en MiniKick (`e4d7502`:
  `music_handler.py`, `music_worker.py`, `youtube_music_provider.py`, `youtube_url_utils.py`, las tablas de
  `database_manager.py` y los servicios del PO token) y propone para SYON:
  - tres puertos nuevos en `syon-app` (`TrackSource`, `MusicPlayer` y `MusicStore`), con la cola, los límites y la
    clasificación de la consulta como lógica pura probada sin red ni disco;
  - dos adaptadores nuevos (`syon-music-ytdlp` y `syon-music-rodio`) y las tablas de música en
    `syon-storage-sqlite`, con una base `music.sqlite3`;
  - un `MusicService` en el engine que reúne todo, con los siete comandos de chat, el overlay de música y las
    respuestas por el chat;
  - reglas de seguridad para el texto de un espectador (solo YouTube, un vídeo y nunca una lista, sin shell, plazos
    y tamaños, caché acotada);
  - los ajustes `[music]`, el subcomando `syon music`, el plan de 12 parches y el criterio de salida.
- Nueve decisiones para el autor (D1 a D9), cada una con opciones y recomendación. Las que más pesan: dónde vive
  yt-dlp (D1), con qué códecs suena el audio ya que `rodio` solo lee WAV (D2) y qué hacer con el PO token sin
  navegador incrustado (D5).
- [`docs/designs/README.md`](../designs/README.md): fila del diseño 011 como `Propuesta`.
- [`docs/requirements/paridad.md`](../requirements/paridad.md): las filas de música y de PO token apuntan al diseño.
- [`docs/estado.md`](../estado.md): el frente de este paso, P44 (hecho), P45 (decisiones del autor) y P46
  (ejecución del plan, bloqueada), y un párrafo de F7 en «Dónde estamos».

**Lo que el diseño señala y no se hizo.**

- El overlay de música necesita dos campos más en `NowPlaying` (`paused` y `requester`). Tocan `overlay.rs` y la
  página `music`, que son del frente de P37 (Claude-B, en curso); quedan para después de P37.

## Parches

1. `0001-docs-estado-tomar-f7-con-el-diseno-011-de-musica-p44.patch`: tomar el frente y reservar este walkthrough.
2. `0002-docs-design-proponer-el-diseno-011-de-musica-y-playlists.patch`: el diseño, el índice, la paridad y
   P45 y P46.
3. `0003-docs-walkthrough-cerrar-el-diseno-011-con-wt-0-7-0-01.patch`: este walkthrough y el cierre de
   P44.

## Archivos afectados

- `docs/designs/011-musica-y-playlists.md` (nuevo) y `docs/designs/README.md`.
- `docs/requirements/paridad.md` (solo las filas de música y de PO token).
- `docs/estado.md` (mis filas y las de P44 a P46) y este walkthrough.

## Verificación

Base `31aa594`, clon limpio de `origin/master` con los tres parches aplicados con `git am` sin `-3` y su propio
`target`.

- `./validar.sh` en verde: `cargo fmt --all --check`, `cargo check --workspace --locked`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`,
  `cargo xtask docs-check`, `cargo xtask arch-check` (13 crates), `cargo deny check` sobre el workspace y sobre el
  prototipo (`advisories ok, bans ok, licenses ok, sources ok`, con `cargo-deny` 0.22.2) y `cargo machete` (0.10.1)
  sin dependencias sin usar. **651 pruebas aprobadas, 0 fallidas y 1 ignorada**, en 48 resultados de prueba.
- Los tres parches no tocan Rust ni dependencias; las comprobaciones que de verdad los alcanzan son `docs-check`
  (enlaces relativos de los Markdown nuevos y cambiados) y la coherencia entre el índice de diseños, el campo
  `Estado` del diseño y `docs/estado.md`, que se contrastó a mano.
- Entorno: Rust 1.91.1 de `apt`. `SHERPA_ONNX_LIB_DIR` apunta a las bibliotecas de sherpa-onnx 2.0.3 bajadas con
  `curl`, con el mismo SHA-256 que fija la CI (`898e710a…bd33`), porque el `build.rs` de `sherpa-onnx-sys` no valida el
  certificado del proxy de este entorno (como en [WT-0.6.0_08](WT-0.6.0_08.md)).
- Lo que dice el diseño sobre MiniKick se contrastó leyendo su código en `e4d7502`. Dos afirmaciones del propio
  diseño son una recomendación y no un hecho: que el `m4a` de YouTube lo decodifique `symphonia` dentro de `rodio`
  0.23 (D2) y que exista un generador externo de PO token que se enchufe a yt-dlp (D5).
- **No ejecutadas:** nada contra YouTube ni contra yt-dlp (este entorno no llega a YouTube); la comprobación de que
  el diagrama Mermaid del diseño se dibuja, que no se renderizó; y los comandos de la CI de Windows.

## Riesgos conocidos

- Mientras el autor no decida D1 a D9 (P45), P46 está bloqueado y nada de F7 se implementa.
- La sección 8 del diseño toca archivos del frente de overlays (P37). Si P37 cambia el contrato `NowPlaying` por su
  cuenta, el diseño habrá que ajustarlo.
- El PO token es la pieza más frágil de F7 y la menos verificada: D5 propone no bloquear el resto por ella.
- Bajar audio de YouTube con yt-dlp puede ir contra sus términos. El diseño pide anotarlo en «Pendiente de decidir o
  verificar» de `docs/estado.md` al aceptarlo, junto a la verificación análoga que ya hay antes de F10.

## Firma

Firmado: Claude-C · 2026-12-02 · base 31aa594 · parches 0001 a 0003 · concluido
