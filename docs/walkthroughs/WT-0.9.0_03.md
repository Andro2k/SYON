# WT-0.9.0_03: subir el toolchain a 1.100.1 para GPUI Kit (P64)

## Contexto

El spike de [WT-0.9.0_02](WT-0.9.0_02.md) midió que `gpui-kit =0.12.0` no compila con Rust `1.91.1` y sí con `1.100.1`.
El 2026-12-06 el autor eligió subir el toolchain (opción a de P64). El plan del diseño 016 pide que ese cambio vaya en un
parche aparte del crate `syon-ui`, así que este trabajo **no añade `syon-ui` ni ninguna dependencia**: solo mueve el
toolchain y corrige lo que el toolchain nuevo avisa. Base: `5c9c24a`.

## Cambios

**Código (comportamiento igual)**

- `crates/syon/src/chat_input.rs`: el bucle de `parse_line` pasa a `while let`.
- `crates/syon/src/tui/mod.rs`: el `if` dentro del brazo `KeyCode::Char` pasa a una guarda del `match`; una tecla con Ctrl o
  Alt sigue cayendo en el brazo por defecto.
- `crates/syon-engine/src/webhooks.rs`: `AtomicUsize::fetch_update` está obsoleto en 1.100 y se usa `try_update`, con la misma
  firma. Esta es la única línea que ya no compila con `1.91.1`, por eso va con el cambio del toolchain.

**Toolchain y documentación**

- `rust-toolchain.toml` a `1.100.1` y `rust-version` del workspace a `1.100`.
- README (insignia y requisitos), comentario de la CI y pasos de «Cómo retomar» de `docs/estado.md`: `apt` ya no trae esta
  versión y se instala con `micromamba` desde conda-forge (así se hizo aquí).
- Diseño 016 (D9 y criterio 1) y ADR-0036 anotan que el autor confirmó el toolchain; P64 pasa a `docs/pendientes-hechos.md`.

## Archivos afectados

`rust-toolchain.toml`, `Cargo.toml` (solo `rust-version`), `README.md`, `.github/workflows/ci.yml` (solo un comentario),
`crates/syon/src/chat_input.rs`, `crates/syon/src/tui/mod.rs`, `crates/syon-engine/src/webhooks.rs`, `docs/estado.md`,
`docs/pendientes-hechos.md`, `docs/designs/016-interfaz-gpui-kit.md`, `docs/adr/0036-gpui-kit-para-la-interfaz.md` y
`docs/walkthroughs/WT-0.9.0_03.md` (nuevo). `Cargo.lock` no cambia.

## Verificación

Con Rust 1.100.1 (Linux, una CPU, `SHERPA_ONNX_LIB_DIR` apuntando a las bibliotecas descargadas aparte): `cargo fmt --all
-- --check` y `cargo clippy --workspace --all-targets --locked -- -D warnings` pasan; `cargo xtask docs-check` y
`cargo xtask arch-check` pasan.

**No ejecutado:** `cargo test --workspace` (se quedó sin disco al enlazar, no por un fallo), `cargo xtask verify`, `deny` y
`machete`. Las pruebas de `parse_line`, de la TUI y de la cola de webhooks cubren los tres cambios de código; las ejecuta el
autor con `cargo xtask verify`.

## Riesgos conocidos

- Windows y macOS no se probaron con `1.100.1`; la CI de Windows lo dirá.
- `cargo-deny` y `cargo-machete` leen los metadatos con el toolchain estable (`RUSTUP_TOOLCHAIN: stable` en la CI), así que
  no cambian. Si la CI instala `1.100.1` más lento que antes, es el tamaño del componente, no un error.
- Queda para el parche de `syon-ui`: permitir `0BSD` y `BSL-1.0` en `deny.toml` (el autor no lo confirmó todavía) y medir el
  mínimo exacto de Rust.

## Firma

Firmado: Claude-B · 2026-12-06 · base 5c9c24a · parches 0001 a 0004 · P64 hecho; P62 sigue pausado en el parche 2 del plan (crate `syon-ui`)
