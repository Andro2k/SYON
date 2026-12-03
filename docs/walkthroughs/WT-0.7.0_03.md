# WT-0.7.0_03

## Contexto

El autor aceptó el [diseño 011](../designs/011-musica-y-playlists.md) de F7 (música y playlists) el 2026-12-03, en
la versión revisada con el enfoque de Sonora ([WT-0.7.0_02](WT-0.7.0_02.md)). Esta tanda es el parche 1 del plan
del diseño: la aceptación y el ADR que sustituye, para YouTube, el punto 5 de ADR-0004. No toca código.

Base: `045e875`, que ya contiene los tres parches de WT-0.7.0_02. Cuatro parches.

## Cambios

**Documentación.**

- [ADR-0029](../adr/0029-cliente-propio-de-youtube-para-la-musica.md): un cliente propio de YouTube como
  invitado (`syon-music-youtube`) detrás de `TrackSource`, con el audio solo en memoria, sin yt-dlp, sin procesos
  externos, sin PO token y con una lista de hosts de YouTube que también se aplica a las respuestas y las
  redirecciones. El punto 5 de ADR-0004 deja de aplicar a YouTube; su línea de estado lo dice y el resto de esa
  política sigue. La decodificación y el motor de JavaScript quedan para sus propios ADR. No añade dependencias.
- [Diseño 011](../designs/011-musica-y-playlists.md): pasa a `Aceptado` y su sección 14 explica que aceptarlo
  toma D1 a D9 con sus recomendaciones y deja D10 para después del contraste en vivo.
- [`docs/adr/README.md`](../adr/README.md), [`docs/designs/README.md`](../designs/README.md) y
  [`docs/requirements/paridad.md`](../requirements/paridad.md): la fila del ADR-0029, el estado del diseño y las
  filas de música y de PO token.
- [`docs/estado.md`](../estado.md): P45 hecho, P46 libre con el parche 1 hecho, el párrafo de F7 de «Dónde
  estamos» y una línea en «Pendiente de decidir o verificar» sobre los términos de YouTube.

**Supuesto que conviene confirmar.** Aceptar el diseño se leyó como aceptar las recomendaciones de D2 a D9. Si el
autor quiere otra cosa en alguna, lo dice antes de que empiece el parche que la usa.

## Parches

1. `0001-docs-estado-tomar-la-aceptacion-del-diseno-011-y-el-adr-0029-de-f7.patch`: tomar el frente y reservar este
   walkthrough.
2. `0002-docs-adr-adr-0029-cliente-propio-de-youtube-para-la-musica.patch`: el ADR, su fila en el índice y la
   línea de estado de ADR-0004.
3. `0003-docs-design-aceptar-el-diseno-011-de-musica-y-playlists.patch`: el diseño aceptado, el índice, la paridad
   y `docs/estado.md`.
4. `0004-docs-walkthrough-cerrar-la-aceptacion-del-diseno-011-con-wt-0-7-0-03.patch`: este walkthrough y el cierre
   del frente.

## Archivos afectados

- `docs/adr/0029-cliente-propio-de-youtube-para-la-musica.md` (nuevo), `docs/adr/README.md` y
  `docs/adr/0004-politica-de-dependencias.md` (solo la línea de estado).
- `docs/designs/011-musica-y-playlists.md` y `docs/designs/README.md`.
- `docs/requirements/paridad.md` (solo las filas de música y de PO token).
- `docs/estado.md` (mis filas y las de P45 y P46) y este walkthrough.

## Verificación

Base `045e875`, clon limpio de `origin/master` con los cuatro parches aplicados con `git am` sin `-3` y su propio
`target`.

- `./validar.sh` en verde: `cargo fmt --all --check`, `cargo check --workspace --locked`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`,
  `cargo xtask docs-check`, `cargo xtask arch-check`, `cargo deny check` sobre el workspace y sobre el prototipo y
  `cargo machete`. **651 pruebas aprobadas y 0 fallidas.**
- Los cuatro parches no tocan Rust ni dependencias; las comprobaciones que de verdad los alcanzan son `docs-check`
  (enlaces relativos y el índice de ADR) y la coherencia entre el ADR, el estado del diseño, su fila del índice y
  `docs/estado.md`, que se contrastó a mano. Cada parche, aplicado solo sobre el anterior, deja `docs-check` en
  verde: el primero no enlaza este walkthrough y el último lo crea.
- Entorno: Rust 1.91.1 de `apt`; `cargo-deny` 0.22.2 y `cargo-machete` 0.10.1 de sus versiones publicadas.
  `SHERPA_ONNX_LIB_DIR` apunta a las bibliotecas de sherpa-onnx 2.0.3 bajadas con `curl`, con el mismo SHA-256 que fija
  la CI, porque el `build.rs` de `sherpa-onnx-sys` no valida el certificado del proxy de este entorno.
- **No ejecutadas:** nada contra YouTube (este entorno no llega), y los comandos de la CI de Windows.

## Riesgos conocidos

- El ADR-0029 se acepta sin haber visto aún qué clientes sirven audio sin token; el parche 6 del plan (contraste en
  vivo con el autor) puede obligar a otro ADR, o a volver al plan B del reproductor incrustado en OBS.
- Los términos de YouTube: el enfoque reduce el riesgo pero no lo quita, y el autor lo revisa con su propia lectura
  antes de F10.
- Pendiente del autor antes del parche 5: decidir si quiere una separación más estricta de la licencia de Sonora, es
  decir, que quien escriba el cliente no haya leído su código (sección 10 del diseño).
- Los parches del diseño que tocan `overlay.rs` y la página `music` esperan a P37.

## Firma

Firmado: Claude-C · 2026-12-03 · base 045e875 · parches 0001 a 0004 · concluido
