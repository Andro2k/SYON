# WT-0.6.0_09: sincronizar la documentación de P41 (Sherpa-ONNX integrado)

## Contexto

P41 migró el adaptador de voz de un programa externo al crate `sherpa-onnx` ([ADR-0025](../adr/0025-sherpa-onnx-integrado.md),
[WT-0.6.0_04](WT-0.6.0_04.md)), pero parte de la documentación siguió describiendo el proceso externo. El autor
pidió que se haga P41; estaba «Pausado» a nombre de `<IA>-sin-etiqueta` y solo el autor puede reasignarlo, así que
lo retomó `Claude-D`.

Este tramo cubre **solo la documentación** que quedó desfasada. No cambia código, y P42 (fonemizar el español), el
instalador y la prueba al oído siguen fuera: dependen de una decisión del autor o de Windows y de oír la voz.

## Cambios

- `docs/deps.md`: fila nueva de `sherpa-onnx =2.0.3` (`shared`) con motivo, alternativa y riesgo. El riesgo recoge que
  va exacta, que enlaza bibliotecas nativas compartidas que el paquete debe distribuir, que el script de compilación
  de `sherpa-onnx-sys` las descarga salvo que se indique `SHERPA_ONNX_LIB_DIR`, y cómo las aporta la CI. Además se
  corrigen la frase de `syon-tts-kokoro` («solo usa `log` y `tokio`… sin dependencias nuevas») y la fila de `tokio`
  (el crate ya no usa `fs`, `io-util` ni `process`, ni `log`).
- `AGENTS.md`: la lista de crates dice ahora que `syon-tts-kokoro` integra Kokoro en el proceso con `sherpa-onnx`.
- `crates/syon-tts-kokoro/README.md`: reescrito según el código (plazo, cancelación al soltar el future, `.wav.part`,
  hablante y velocidad de `[tts.kokoro]`, resolución de la carpeta del modelo, enlace nativo, pruebas reales y la
  prueba con modelo). El diagrama deja de mostrar el trabajador como pendiente.
- `crates/syon-tts-rodio/README.md`: mismo diagrama desfasado (proceso externo, trabajador pendiente, ajustes de
  programa y modelo); se alinea con el de Kokoro.
- `docs/estado.md`: el frente pasa a «Hecho» y P41 queda «Pausado» con lo hecho y lo que falta.

## Parches

- 0001 `docs(estado)`: retoma P41 y reserva este walkthrough (el `_08` lo usa el cierre de P3 y P39).
- 0002 `docs(deps)`: fila de `sherpa-onnx` y corrección de lo que decía de `syon-tts-kokoro`.
- 0003 `docs(agents)`: línea de `syon-tts-kokoro` en la lista de crates.
- 0004 `docs(readme)`: README de `syon-tts-kokoro`.
- 0005 `docs(readme)`: README de `syon-tts-rodio`.
- 0006 `docs(walkthrough)`: este walkthrough y el cierre del frente.

## Archivos afectados

- `docs/deps.md`
- `AGENTS.md`
- `crates/syon-tts-kokoro/README.md`
- `crates/syon-tts-rodio/README.md`
- `docs/estado.md`
- `docs/walkthroughs/WT-0.6.0_09.md`

No cambia ningún archivo de Rust, `Cargo.toml` ni `Cargo.lock`.

## Verificación

Base `989471b`.

- Cada afirmación nueva de los README y de `deps.md` se contrastó leyendo `crates/syon-tts-kokoro/src/engine.rs`,
  `crates/syon-engine/src/tts.rs`, `crates/syon-app/src/settings.rs`, `Cargo.toml`, `Cargo.lock` y
  `crates/syon-tts-kokoro/Cargo.toml` de esa base.
- Enlaces relativos de los seis archivos tocados: resuelven (comprobación propia equivalente a la parte de enlaces
  de `xtask docs-check`).
- **No ejecutadas:** `cargo xtask docs-check`, `cargo xtask arch-check`, `cargo fmt`, `check`, `clippy`, `test`,
  `cargo deny` y `cargo machete`. El entorno donde se hicieron los parches no tiene toolchain de Rust. Ningún parche
  toca Rust ni dependencias, pero `docs-check` sí aplica a los Markdown: conviene ejecutarlo al aplicarlos.
- **No ejecutada:** la comprobación de que los dos diagramas Mermaid se dibujan. Los cambios son pequeños (títulos,
  clases, una flecha y la eliminación de un nodo), pero no se renderizaron.
- **No ejecutada:** nada con el modelo real ni con Windows; el contraste al oído sigue a cargo del autor.

## Observaciones fuera de este tramo

Dependen de una decisión del autor y no se tocaron:

- **ADR-0021** sigue «Aceptada» y su título y su fila de `docs/adr/README.md` dicen «como proceso externo». El
  ADR-0025 lo desplaza en esa parte pero no lo declara, y la decisión de quedarse **solo con Kokoro** de ese ADR
  sigue vigente. Los estados que admite el índice son `Propuesta`, `Aceptada`, `Reemplazada por ADR-NNNN` y
  `Descartada`: marcarlo `Reemplazada` perdería la parte vigente, así que conviene decidir cómo reflejarlo (por
  ejemplo, una nota de «sustituida en la parte del proceso externo por ADR-0025»).
- Siguen hablando del proceso externo `docs/designs/006-tts.md`, `docs/roadmap.md` (línea del motor de TTS) y la
  lista de decisiones de `docs/estado.md`.
- El ADR-0021 descartó el crate oficial «porque su build descarga» las bibliotecas; es el riesgo que el ADR-0025
  aceptó y que explica los fallos de la CI de [WT-0.6.0_07](WT-0.6.0_07.md).

## Pendiente de P41

- Decidir y construir la fonemización del español (P42): sin ella el audio sale casi vacío.
- Generar el paquete Windows real con el modelo y las bibliotecas, y contrastar la voz al oído.
- Decidir si la carga del modelo (unos 13 s la primera vez) sale del arranque del engine.

## Firma

Firmado: Claude-D · 2026-12-02 · base 989471b · parches 0001 a 0006 · concluido el tramo de documentación; P41 sigue pausado
