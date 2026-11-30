# WT-0.5.0_08: cargo check sin --all-targets en validar.sh y la CI (P30)

## Contexto

Con `--all-targets`, Cargo une las funciones de las dependencias de desarrollo a las normales. En
`syon-tts-kokoro` la función `macros` de `tokio` solo la declaraba una dependencia de desarrollo: el crate no
compilaba con un `cargo build` normal y ni `clippy --all-targets` ni las pruebas lo vieron. La declaración ya se
corrigió; este cambio añade la comprobación que lo habría detectado.

## Cambios

- `validar.sh`: ejecuta `cargo check --workspace --locked` antes de clippy y las pruebas, en la misma cadena
  con fail-fast.
- `.github/workflows/ci.yml`: el mismo comando, antes de clippy.
- `README.md` y `AGENTS.md`: la lista de comprobaciones incluye el comando.
- `docs/estado.md`: frente y P30 pasan a «Hecho».

## Parches

- 0001 `docs(estado)`: toma el frente y reserva este walkthrough (el `_07` lo usa el frente de recompensas).
- 0002 `ci`: el cambio de `validar.sh`, la CI y las listas de comprobaciones.
- 0003 `docs(walkthrough)`: este walkthrough y el cierre de P30.

## Archivos afectados

- `validar.sh`
- `.github/workflows/ci.yml`
- `README.md`
- `AGENTS.md`
- `docs/estado.md`
- `docs/walkthroughs/WT-0.5.0_08.md`

## Verificación

- `cargo check --workspace --locked` sobre la base `91b8e4c`: correcto (Rust 1.91.1).
- Prueba de mutación: quitando `macros` solo de las dependencias normales de `syon-tts-kokoro`,
  `cargo check -p syon-tts-kokoro --locked` falla (`could not find join in tokio`) y con `--all-targets` pasa,
  que es el fallo que la comprobación nueva debe atrapar. Cambio revertido.
- `bash -n validar.sh` y lectura del YAML de la CI: correctos.
- `cargo xtask docs-check`, `cargo machete .` y `cargo deny` (workspace y prototipo): correctos sobre `91b8e4c`
  con los parches 0001 y 0002.
- **No ejecutadas por mí:** `./validar.sh` completo (fmt, clippy `-D warnings`, pruebas) sobre un clon limpio
  de `origin/master` con los parches aplicados con `git am`, ni la CI de Windows; las ejecuta el autor y avisa
  del resultado. Los parches se rebasaron después sobre `3bc794d` (sin conflictos) y no se recompiló.

## Riesgos conocidos

- La comprobación añade una compilación del workspace a la CI y a `validar.sh`; comparte solo en parte la caché
  con clippy, así que alarga unos minutos la ejecución.

## Firma

Firmado: Claude-C · 2026-11-30 · base 3bc794d · parches 0001 a 0003 · parcial: falta la validación final en clon limpio y la CI de Windows, a cargo del autor
