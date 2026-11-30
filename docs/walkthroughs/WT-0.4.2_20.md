# WT-0.4.2_20: pulido del adaptador de Kokoro (P12)

## Contexto

Pendiente P12, anotado en la revisión del [WT-0.4.2_05](WT-0.4.2_05.md): cinco hallazgos menores sobre
`syon-tts-kokoro` que quedaron sin corregir. Base: `origin/master` en `46af5f9`. Se cierran cuatro en el
adaptador; el quinto depende del engine y va con el parche 6 de P4.

## Qué se comprobó

- **Disco bloqueante:** `run` es `async` y llamaba a `std::fs::create_dir_all`, a `is_file` (tres veces en
  `model_dir` y otra tras la síntesis), a `is_dir` dentro de `args` y a `remove_file`.
- **`stderr` sin límite:** `wait_with_output` lo junta entero en memoria antes de que `last_line` se quede con
  una sola línea de 200 caracteres.
- **WAV parcial:** al vencer el plazo y al salir con error se borraba, pero si la espera daba error
  (`output_result.map_err(..)?`) se devolvía sin borrar, y tampoco se borraba si quien llamaba soltaba el futuro.
- **Windows:** el programa se lanzaba sin `CREATE_NO_WINDOW`. `tokio::process::Command::creation_flags` existe en
  la versión del lock (1.54.1).
- **El engine y `TtsError::Failed`:** no hay trabajador de TTS en `syon-engine` todavía, así que no hay dónde
  redactar el detalle antes de registrarlo.

## Cambios

- **`syon-tts-kokoro` (`src/engine.rs`):**
  - Las comprobaciones de disco usan `tokio::fs`. `args` recibe la carpeta de datos de `espeak-ng` ya
    comprobada y deja de tocar el disco.
  - `read_tail` lee `stderr` hasta el final y guarda solo las últimas líneas completas dentro de 8 KiB. Lo que
    no cabe se descarta sobre la marcha, así el programa no se bloquea con la tubería llena. Una sola línea
    mayor que el tope no deja detalle: sería un fragmento cortado al que no se le podría quitar el texto leído.
  - `PartialWav` borra el WAV al soltarse salvo que se llame a `keep`. Cubre el fallo del programa, el plazo
    vencido, el error de la espera y el futuro soltado. Al vencer el plazo se espera con `child.kill()` a que
    el proceso muera antes de borrar.
  - En Windows se lanza con `CREATE_NO_WINDOW`.
  - Pruebas nuevas: tres de `read_tail` (corren también en Windows) y cuatro con programa falso (`stderr` de 2 MB
    con una última línea, una línea de 2 MB sin salto, futuro soltado a mitad de la síntesis y carpeta de
    datos de `espeak-ng`).
- **`Cargo.toml` y `docs/deps.md`:** `tokio` gana `fs`, `io-util` y `rt` en este crate. `rt` hace falta porque
  `tokio::fs` usa `spawn_blocking` y sin ella entra en pánico en ejecución. `Cargo.lock` no cambia.
- **`README.md` de `syon-tts-kokoro` y `docs/designs/006-tts.md`:** el comportamiento nuevo y, en el parche 6 del
  plan, que el engine redacte `TtsError::Failed` antes de registrarlo.
- **`docs/estado.md`:** mi fila de frentes y la de P12.

## Parches

- `0001-docs-estado-anotar-el-frente-del-pulido-del-adaptado.patch`
- `0002-fix-tts-kokoro-no-bloquear-el-runtime-acotar-stderr-.patch`
- `0003-docs-tts-kokoro-documentar-el-nuevo-comportamiento-y.patch`
- `0004-docs-walkthrough-cerrar-el-pulido-del-adaptador-de-K.patch`

## Verificación ejecutada

Clon limpio de `origin/master` (`46af5f9`), `git am` de los tres primeros parches sin `-3`, `target` propio y
los comandos de la CI, todos con resultado correcto:

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `cargo test --workspace --locked`: 463 pruebas pasan, 0 fallan (23 en `syon-tts-kokoro`).
- `cargo xtask docs-check` y `cargo xtask arch-check`
- `cargo deny check` y `cargo machete .`

Además, `cargo clippy -p syon-tts-kokoro --all-targets --target x86_64-pc-windows-msvc -- -D warnings` pasa, así
que el código de Windows compila. Con el walkthrough aplicado se repitieron `docs-check` y `arch-check`.

Notas del entorno:

- Rust 1.91.1 (el de `rust-toolchain.toml`), `cargo-deny` 0.22.2 y `cargo-machete` 0.10.1 vienen de conda-forge,
  no de `rustup`; las versiones de las dos herramientas pueden no ser las de la CI. No se usó `./validar.sh`:
  se lanzaron a mano los comandos de la CI.
- La primera pasada de `test` falló porque el disco del entorno se llenó (`ld` murió con un error de bus), no
  por el código; se repitió tras liberar espacio.
- No se comprobó que las pruebas nuevas fallen con el código anterior.

## Riesgos conocidos

- **Último punto de P12 abierto:** que el engine redacte `TtsError::Failed` antes de registrarlo. Queda anotado
  en el parche 6 del diseño 006 y en la fila de P12.
- **Windows sin ejecutar:** el borrado tras `kill` y `CREATE_NO_WINDOW` solo se comprobaron compilando; las
  pruebas con programa falso son de Unix y el contraste real con `sherpa-onnx-offline-tts` es del autor.
- **Futuro soltado en Windows:** `kill_on_drop` mata el proceso, pero la guarda borra el WAV en ese mismo
  instante y, si el proceso aún lo tiene abierto, el borrado puede fallar y el archivo quedar en la carpeta de
  audio. Al vencer el plazo no pasa, porque ahí sí se espera.
- La guarda hace un `unlink` bloqueante dentro de `Drop`, que no puede ser asíncrono.
