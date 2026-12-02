# WT-0.6.0_07: reparar el enlace de sherpa-onnx en la CI y mejorar los workflows

## Contexto

La ejecución de la CI posterior a la integración de Sherpa-ONNX (P41, [ADR-0025](../adr/0025-sherpa-onnx-integrado.md))
terminó con error en los dos jobs `check` y con el job `audit` en verde. Los fallos eran de enlace, en
`cargo test --workspace --locked`:

- Ubuntu: `rust-lld: error: unable to find library -lsherpa-onnx-c-api` y `-lonnxruntime`, al enlazar las
  pruebas de `syon-tts-kokoro` y de `syon-engine`.
- Windows: `LINK : fatal error LNK1181: cannot open input file 'sherpa-onnx-c-api.lib'`, en las mismas pruebas.

`cargo check` y `cargo clippy` pasaron porque no enlazan. En esa ejecución `sherpa-onnx-sys` no se recompiló:
salió de una caché de `target` restaurada con una clave parcial (`full match: false`).

**Causa.** Seguro: al enlazar, las bibliotecas nativas no estaban en la ruta de búsqueda. Lo más probable, según el
comentario del autor en `aefb084` (no lo comprobé yo): el script de `sherpa-onnx-sys` deja las bibliotecas en
`target/sherpa-onnx-prebuilt` y `rust-cache` vacía ese directorio al restaurar, de modo que el script ve la carpeta y
no vuelve a descargarlas. Los logs que se analizaron son anteriores a `d210a0f` y `aefb084`, que ya intentaron
arreglarlo con `SHERPA_ONNX_ARCHIVE_DIR` y una limpieza de la caché; **no se vio el resultado de la CI con esos
commits**.

Los logs de `audit` mostraban además la toolchain 1.91.1 descargada tres veces.

## Cambios

- `.github/workflows/ci.yml`, job `check`: un paso nuevo baja del release oficial de `k2-fsa/sherpa-onnx` las
  bibliotecas dinámicas de la versión fijada (`SHERPA_ONNX_VERSION`, comprobada contra la `=2.0.3` de
  `Cargo.toml`), verifica su SHA-256 y exporta `SHERPA_ONNX_LIB_DIR` (compilación), `LD_LIBRARY_PATH` en Linux y
  `PATH` en Windows (ejecución de las pruebas). La matriz lleva el archivo y la suma de cada sistema. Como las
  bibliotecas viven fuera de `target`, la caché ya no puede dejarlas a medias.
- **Sustituye** el apaño de `d210a0f` y `aefb084`: el paso de limpieza, `SHERPA_ONNX_ARCHIVE_DIR`,
  `cache-directories` y el paso de PowerShell. Se conservan sus otros cambios (`checkout@v6`, `concurrency`,
  `--no-install-recommends`, `fmt` antes de la caché y `save-if`).
- `Swatinem/rust-cache`: `prefix-key: v1-rust` descarta las cachés anteriores y `key` lleva la versión de
  sherpa-onnx.
- Todo el workflow: `timeout-minutes`, `workflow_dispatch` y `persist-credentials: false`.
- Job `audit`: `cargo-deny` y `cargo-machete` se instalan con `taiki-e/install-action` y corren en el ejecutor con
  `RUSTUP_TOOLCHAIN=stable`, con los mismos criterios de antes (`--all-features`, `--log-level warn`, workspace y
  prototipo).
- `docs/estado.md`: el frente pasa a «Hecho» y se abre P43 para lo que solo puede ver el autor.

## Parches

- 0001 `docs(estado)`: toma el frente y reserva este walkthrough (el `_06` lo usa el cierre de P3, P16, P18, P21 y P24).
- 0002 `fix(ci)`: las bibliotecas de sherpa-onnx y la caché nueva. **Es el que arregla el enlace** y el que sustituye
  el apaño anterior.
- 0003 `ci`: `timeout-minutes`, `workflow_dispatch` y `persist-credentials: false`.
- 0004 `ci(audit)`: `cargo-deny` y `cargo-machete` sin contenedor. Es independiente: se puede descartar sin perder el
  arreglo.
- 0005 `docs(walkthrough)`: este walkthrough y el cierre del frente.

## Archivos afectados

- `.github/workflows/ci.yml`
- `docs/estado.md`
- `docs/walkthroughs/WT-0.6.0_07.md`

No cambia ningún archivo de Rust, `Cargo.toml` ni `Cargo.lock`.

## Verificación

Base `aefb084`.

- `actionlint` 1.7.12 sobre `ci.yml` tras los parches 0002, 0003 y 0004: sin avisos.
- El paso de las bibliotecas, extraído del YAML y ejecutado con bash simulando el ejecutor de Linux
  (`RUNNER_TEMP`, `GITHUB_ENV`, `GITHUB_PATH`): descarga, verifica el SHA-256, extrae `libonnxruntime.so`,
  `libsherpa-onnx-c-api.so` y `libsherpa-onnx-cxx-api.so` y exporta las tres variables. Con un SHA-256 erróneo
  falla (`FAILED`, salida 1) y con `SHERPA_ONNX_VERSION` distinta de `Cargo.toml` falla con un `::error`.
- Los SHA-256 se calcularon sobre los archivos descargados de los releases `v2.0.3` oficiales: Linux
  `sherpa-onnx-v2.0.3-linux-x64-shared-lib.tar.bz2` (10 072 252 bytes) y Windows
  `sherpa-onnx-v2.0.3-win-x64-shared-MT-Release-lib.tar.bz2` (8 551 938 bytes). El de Windows trae `lib/` con
  `sherpa-onnx-c-api.lib`, `onnxruntime.lib` y las DLL correspondientes.
- Sintaxis de `cargo deny` con `cargo-deny` 0.22.2: las opciones (`--manifest-path`, `--all-features`,
  `--log-level`) se aceptan antes de `check`; después de `check` esa versión las rechaza, y así quedó escrito.
- Enlaces relativos de `docs/estado.md` y de este archivo: resuelven (comprobación propia equivalente a la parte de
  enlaces de `xtask docs-check`).
- **No ejecutadas:** `cargo fmt`, `check`, `clippy`, `test`, `xtask docs-check`, `xtask arch-check`, `cargo deny`
  y `cargo machete`. El entorno donde se hicieron los parches no tiene toolchain de Rust ni acceso a su servidor de
  descargas. Ningún parche toca Rust ni dependencias, pero `docs-check` sí aplica a los Markdown: conviene
  ejecutarlo al aplicarlos.
- **No ejecutada:** la CI remota (Ubuntu y Windows). Es la única prueba real del arreglo (P43).
- **No ejecutada:** la rama de Windows del paso de las bibliotecas (`cygpath`, `PATH`, extracción con `tar -j` o,
  si falla, con Python). Se escribió leyendo el contenido del archivo y cómo se comporta Git Bash, sin correrla.

## Riesgos conocidos

- Si el enlace falla por otra razón, el `ls -l` del paso deja en el log qué bibliotecas hay y dónde, que es lo
  primero que habría que mirar.
- Este cambio reemplaza un arreglo del autor cuyo resultado no se vio. Si ese ya pasa en verde, el parche 0002 sigue
  siendo válido por ser determinista (versión y suma fijadas), pero no es imprescindible: se puede descartar y
  quedarse con los parches 0003 y 0004.
- Subir la versión de `sherpa-onnx` obliga a cambiar `SHERPA_ONNX_VERSION` y los dos SHA-256 a la vez; si se olvida,
  el paso falla con un mensaje claro antes de compilar nada.
- El parche 0004 cambia la herramienta de auditoría: debe verse en verde en la primera ejecución.

## Observaciones fuera de este frente

No se tocaron por pertenecer al frente de P41 o a archivos de otros:

- `docs/deps.md` no tiene fila de `sherpa-onnx`, y `AGENTS.md` pide una por cada dependencia directa nueva.
- La lista de crates de `AGENTS.md` aún describe `syon-tts-kokoro` como «Kokoro con sherpa-onnx-offline-tts como
  proceso externo»; desde el ADR-0025 es una biblioteca integrada.
- `deny.toml`: el aviso `RUSTSEC-2026-0543` se ignora, pero en el workspace raíz ya no coincide con ningún crate
  (`advisory-not-detected`). Solo es un aviso; sigue haciendo falta para el prototipo.

## Firma

Firmado: Claude-D · 2026-12-02 · base aefb084 · parches 0001 a 0005 · concluido; falta ver la CI remota (P43)

Los commits de esta tanda llevan el trailer `Agente: Claude-sin-etiqueta`, de antes de recibir la etiqueta; el autor asignó después `Claude-D` (regla 8).
