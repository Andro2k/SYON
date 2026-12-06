# WT-0.8.0_04: contraste en vivo de los webhooks y cierre de F8

## Contexto

El [diseño 014](../designs/014-webhooks-salientes.md) quedó implementado en [WT-0.8.0_03](WT-0.8.0_03.md) y su
criterio de salida pedía un contraste en vivo del autor (P60). El autor lo hizo el 2026-12-06 y pidió cerrar F8 con ese
resultado. Este cambio solo registra el resultado y cierra la fase; no toca código.

## Resultado del contraste (dado por el autor)

- Con un webhook real de Discord, `syon webhooks add --format discord` y `syon webhooks test` funcionaron, tras ajustar
  los nombres de los eventos del destino a los de SYON (los de la sección 5 del diseño; `syon webhooks add` rechaza un
  nombre desconocido y lista los válidos).
- Constantes de D6 (1000 pendientes, 4 intentos, 30 s, 1,5 s): el autor no aportó ningún dato. Siguen siendo las de
  MiniKick y su revisión queda abierta.
- No se informó del receptor propio con `--generate-secret` y la firma, ni de un canje y un mensaje reales con
  `syon run`, ni de `/webhooks reload|disable|enable` en la TUI. No se da por probado.
- El autor no trajo hallazgos de F5 (P40, P55) ni de F4 (P50, P41); esos pendientes no cambian.

## Cambios por capa

- **Documentación:** el diseño 014 corrige su referencia (P55 era P60) y anota que las constantes de D6 siguen abiertas;
  la fila de webhooks de la paridad refleja lo contrastado; `docs/estado.md` cierra F8, pasa P60 a «Hecho» por lo hecho
  y abre P63 con el resto.
- Sin cambios en ningún crate, en F7 ni en F9.

## Parches

1. `docs(estado): reservar WT-0.8.0_04 y tomar P60`
2. `docs(design): anotar el contraste con Discord en el diseño 014 y la paridad`
3. `docs(walkthrough): cerrar F8 con el contraste en vivo con Discord`

## Archivos afectados

`docs/estado.md`, `docs/designs/014-webhooks-salientes.md`, `docs/requirements/paridad.md` y este archivo.

## Verificación ejecutada

- `cargo xtask docs-check`: sin problemas.
- `cargo machete .` (0.10.1): sin dependencias sin usar.
- `cargo deny --manifest-path Cargo.toml --all-features --log-level warn check` (0.22.1): advisories, bans, licenses y
  sources correctos.
- **No ejecutado:** `cargo xtask verify` (fmt, clippy, pruebas) en un clon limpio. Los tres parches solo cambian
  documentación y lo ejecuta el autor.

## Riesgos conocidos

- F8 queda cerrada por encargo del autor con el contraste de Discord; la firma HMAC, el flujo real de eventos y las
  constantes de D6 no están contrastados (P63).

## Firma

Firmado: Claude-D · 2026-12-06 · base dd74af3 · parches 0001 a 0003 · parcial: falta `cargo xtask verify`, que ejecuta el autor, y el resto del contraste, anotado en P63
