# WT-0.7.0_02

## Contexto

Revisión del [diseño 011](../designs/011-musica-y-playlists.md) de F7 (música y playlists), que se propuso en
[WT-0.7.0_01](WT-0.7.0_01.md) con yt-dlp como proceso externo y una caché de audio en disco. El autor pidió revisar
cómo reproduce Sonora la música de YouTube y el 2026-12-03 prefirió ese enfoque, por los términos de YouTube: un
cliente propio y reproducción en streaming. Esta tanda no toca código; reescribe el diseño con ese enfoque.

Base: `6281b92`, que ya contiene los tres parches de WT-0.7.0_01. Tres parches.

## Cambios

**Documentación.**

- [Diseño 011](../designs/011-musica-y-playlists.md), sigue `Propuesta`, ahora revisado el 2026-12-03. Lo
  que cambia:
  - Nueva sección «Qué hace Sonora», leída en `sonorahq/sonora` (`186a4dc`) y `sonorahq/ytmusic-rs` (`22ee5d4`):
    cliente propio, orden de clientes (primero los que YouTube sirve sin PO token), lectura del audio por rangos de
    1 MiB, AAC en fMP4 decodificado con Symphonia y un navegador oculto solo para el token. Es referencia de ideas:
    ambos son GPL-3.0-or-later y no se copia código.
  - El adaptador `syon-music-ytdlp` pasa a `syon-music-youtube`, un cliente de invitado. El puerto `TrackSource`
    pasa de «bajar a un archivo de la caché» a `search`, `lookup` y `open`, que devuelve la pista entera en
    memoria. Desaparecen `ytdlp_path` y `cache_max_mb`; entra `max_track_mb`.
  - Seguridad reescrita: solo hosts de YouTube, también en las respuestas y las redirecciones, nada de audio en
    disco (con una prueba que lo compruebe) y una sección de licencia.
  - Sección de términos de YouTube que dice lo que el enfoque evita (copias de audio, programas que bajan
    archivos, cuentas, suscripciones) y lo que no (sigue usando la API interna y no documentada de YouTube), y
    nombra la alternativa del reproductor oficial incrustado en OBS.
  - El PO token pasa a no tenerse (D5, sin navegador) y el motor de JavaScript queda para después del contraste en
    vivo (D10, nueva). D1 recoge la inclinación del autor por el enfoque de Sonora y D2 propone leer la pista entera
    a memoria antes de decodificar.
  - Plan de parches rehecho (13 parches), con un contraste en vivo con el autor como parche 6, y criterio de salida
    con «ningún archivo de audio en disco».
- [`docs/designs/README.md`](../designs/README.md): título de la fila del diseño 011.
- [`docs/requirements/paridad.md`](../requirements/paridad.md): las filas de música y de PO token reflejan el
  enfoque; la caché local de audio deja de ser parte de la paridad, por decisión del autor.
- [`docs/estado.md`](../estado.md): P47 (hecho), P45 con D1 a D10 y el párrafo de F7 de «Dónde estamos».

## Parches

1. `0001-docs-estado-tomar-p47-para-revisar-el-diseno-011-con-el-enfoque-de-sonora.patch`: tomar el frente y
   reservar este walkthrough.
2. `0002-docs-design-revisar-el-diseno-011-con-el-enfoque-de-sonora.patch`: la revisión del diseño, el índice, la
   paridad y P45.
3. `0003-docs-walkthrough-cerrar-la-revision-del-diseno-011-con-wt-0-7-0-02.patch`: este walkthrough y el cierre de
   P47.

## Archivos afectados

- `docs/designs/011-musica-y-playlists.md` y `docs/designs/README.md`.
- `docs/requirements/paridad.md` (solo las filas de música y de PO token).
- `docs/estado.md` (mis filas y las de P45 y P47) y este walkthrough.

## Verificación

Base `6281b92`, clon limpio de `origin/master` con los tres parches aplicados con `git am` sin `-3` y su propio
`target`.

- `./validar.sh` en verde: `cargo fmt --all --check`, `cargo check --workspace --locked`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`,
  `cargo xtask docs-check`, `cargo xtask arch-check`, `cargo deny check` sobre el workspace y sobre el prototipo y
  `cargo machete`. **651 pruebas aprobadas y 0 fallidas.**
- Los tres parches no tocan Rust ni dependencias; las comprobaciones que de verdad los alcanzan son `docs-check`
  (enlaces relativos de los Markdown nuevos y cambiados) y la coherencia entre el índice de diseños, el campo
  `Estado` del diseño y `docs/estado.md`, que se contrastó a mano.
- Entorno: Rust 1.91.1 de `apt`; `cargo-deny` 0.22.2 y `cargo-machete` 0.10.1 de sus versiones publicadas.
  `SHERPA_ONNX_LIB_DIR` apunta a las bibliotecas de sherpa-onnx 2.0.3 bajadas con `curl`, con el mismo SHA-256 que fija
  la CI, porque el `build.rs` de `sherpa-onnx-sys` no valida el certificado del proxy de este entorno.
- Lo que el diseño dice de Sonora se contrastó leyendo su código; no se ejecutó nada de él.
- **No ejecutadas:** nada contra YouTube (este entorno no llega a YouTube), así que no se sabe qué clientes sirven
  audio sin token hoy ni si `symphonia` abre el AAC en fMP4 de `rodio` 0.23; el dibujo del diagrama Mermaid, y los
  comandos de la CI de Windows.

## Riesgos conocidos

- Que el cliente propio exige mantenerse al día con YouTube, que lo cambia sin avisar; yt-dlp repartía ese trabajo
  con su comunidad.
- Que el enfoque reduce el riesgo con los términos de YouTube pero no lo quita: sigue usando su API interna. La
  alternativa del reproductor oficial incrustado queda como D1, opción C.
- Que quien escribió el diseño leyó el código de Sonora (GPL); el diseño pide escribir el cliente desde el
  comportamiento y deja al autor decidir si quiere una separación más estricta antes del parche 5.
- P46 sigue bloqueado hasta que el autor decida D1 a D10 (P45), y los parches de overlay esperan además a P37.

## Firma

Firmado: Claude-C · 2026-12-03 · base 6281b92 · parches 0001 a 0003 · concluido
