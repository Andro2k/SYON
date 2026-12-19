# WT-0.10.1_18: limpieza de xtask y salida de fallos en verify

## Contexto

Revisión de mantenimiento de `xtask` sobre `5ff3eb1` (`origin/master`):

1. Cuando fallaba `cargo test --workspace --locked` dentro de `cargo xtask verify`, `failure_excerpt` concatenaba `stdout` + `stderr` y mostraba solo las últimas 8 líneas, por lo que el cierre de Cargo en `stderr` desplazaba el *panic* y la lista `failures:` de `stdout`.
2. `xtask/src/json.rs` mantenía un lector JSON propio pese a que `xtask/Cargo.toml` ya incluye `serde_json` (usado por `notices.rs`); el comentario de cabecera citaba [ADR-0004](../adr/0004-politica-de-dependencias.md), aunque dicho ADR no restringe `xtask` a `std`.
3. Varias utilidades de `xtask` duplicaban el cálculo SHA-256 en memoria, dejaban `.github/workflows/release.yml` fuera de `sync-sherpa` o tenían pequeños bordes en validación de rutas, enlaces Markdown en línea y limpieza de carpetas temporales de prueba.

No se modificaron dependencias (`Cargo.toml` / `Cargo.lock`) ni ningún ADR.

## Cambios por capa

- **`xtask/src/verify.rs`:** se añade `test_failure_excerpt` para que, cuando falla el paso `test`, se omitan líneas `test ... ... ok` de `stdout`, se conserven hasta las últimas 80 líneas restantes y se añada el cierre de `stderr` (últimas 8 líneas). `fmt` y `clippy` siguen usando `failure_excerpt`.
- **`xtask/src/json.rs` (eliminado):** sustituido por `serde_json` en `arch_check.rs`.
- **`xtask/src/arch_check.rs`:** `members_from_metadata` pasa a `serde_json` con structs `Deserialize`, `rules_broken` lee el número de regla completo (`split_whitespace().next()`) y se unifican las pruebas repetidas de adaptadores en `los_adaptadores_se_reconocen_por_prefijo`.
- **`xtask/src/main.rs`:** se retira `mod json`, se centraliza la ruta raíz en `workspace_root()` y se endurece `parse_verify_args` (acepta `--jobs <n>`, `--jobs=<n>` y `--notify`; rechaza opciones desconocidas o `--jobs` sin valor con código `2`).
- **`xtask/src/tts_bundle.rs`:** se añade `sha256_file` por bloques de 64 KiB (compartido con `package.rs` y `sync_sherpa.rs`), `sha256_hex` pasa a `#[cfg(test)]`, se exige que todos los componentes de la ruta sean `Component::Normal(_)` (cubre `C:foo.bin` y `\foo.bin` en Windows), se compara `fs::metadata().len()` antes de calcular el hash y los errores incluyen `file.path`.
- **`xtask/src/package.rs`:** se reutiliza `tts_bundle::sha256_file` en `write_checksums` (sin depender directamente de `sha2`), se corrige `MODEL_RELEASES` a `Andro2k/SYON` y `TempDir` implementa `Drop`.
- **`xtask/src/sync_sherpa.rs`:** además de `ci.yml`, `tts_bundle.rs` y `docs/tts-package-manifest.example.json`, actualiza `.github/workflows/release.yml` (`SHERPA_ONNX_VERSION` y `SHERPA_SHA256` con el hash de Windows); transforma los cuatro archivos en memoria antes de escribirlos; calcula hashes en *streaming* con `sha256_file`; conserva la indentación en `update_tts_bundle`.
- **`xtask/src/docs_check.rs`:** `check_adr_index` evita un posible *panic* UTF-8 usando `name.as_bytes().get(..4)`, `extract_links` ignora tramos de código en línea (`` `...` `` / `` ``...`` ``) y `TempDir` implementa `Drop`.
- **`xtask/src/notices.rs`:** el test usa contador atómico y `TempDir` con `Drop`.
- **Documentación:** este walkthrough, nueva fila cerrada en `docs/estado.md` y traslado de la fila cerrada más antigua (`WT-0.10.1_08`) a `docs/frentes-hechos.md`.

## Parches

- `0001` — `fix(xtask): mostrar fallos de stdout en verify cuando falla cargo test` (`xtask/src/verify.rs`).
- `0002` — `refactor(xtask): eliminar json.rs y endurecer utilidades` (`xtask/src/json.rs` y 7 módulos de `xtask/src/`).
- `0003` — `docs(walkthrough): documentar limpieza de xtask y ajuste de verify en WT-0.10.1_18` (`docs/walkthroughs/WT-0.10.1_18.md`, `docs/estado.md`, `docs/frentes-hechos.md`).

## Archivos afectados

- `xtask/src/json.rs` (eliminado)
- `xtask/src/{arch_check,docs_check,main,notices,package,sync_sherpa,tts_bundle,verify}.rs`
- `docs/walkthroughs/WT-0.10.1_18.md` (nuevo)
- `docs/estado.md`
- `docs/frentes-hechos.md`

## Verificación ejecutada

- `cargo fmt -p xtask` y `cargo fmt --all --check`: pasa.
- `cargo clippy -p xtask --all-targets --locked -- -D warnings`: pasa.
- `cargo test -p xtask --locked`: 48 passed; 0 failed; 0 ignored (0.22 s).
- `cargo xtask docs-check`: `docs-check: sin problemas` (repetido tras crear este walkthrough).
- `cargo xtask arch-check`: `arch-check: sin problemas (22 crates)`.
- `cargo xtask verify`: no ejecutado: lo ejecuta el autor antes de fusionar.
- `cargo deny` y `cargo machete`: no ejecutados (sin cambios en dependencias ni `Cargo.lock`).
- `cargo xtask sync-sherpa` (con descarga) y `cargo xtask package` (Inno Setup): no ejecutados en vivo; cubiertos por pruebas unitarias.

## Riesgos conocidos

- El prefijo `syon-report-` sigue en `ADAPTER_PREFIXES` de `xtask/src/arch_check.rs` porque conserva su prueba; `syon-report-http` sí figura en `docs/estado.md` (WT-0.10.1_14).
- `extract_sherpa_version` en `sync_sherpa.rs` sigue esperando `sherpa-onnx` en una sola línea dentro de `Cargo.toml`.
- `P130` (probar `cargo xtask verify --notify` en Windows) continúa abierto a cargo del autor.
- `docs_check.rs` aún no valida `docs/designs/README.md` ni `docs/frentes-hechos.md`.

## Firma

Firmado: Gemini-C · 2026-12-19 · base 5ff3eb1 · parches 0001 a 0003 · concluido
