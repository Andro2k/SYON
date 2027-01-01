# WT-0.11.3_09: límite de tiempo por prueba en `verify`

## Contexto

Una prueba colgada de `syon-overlay-obs` paró las pruebas sin que se viera el motivo.

## Cambios

- `xtask`: el paso `test` usa nextest, hay un paso `doctest` y el diagnóstico omite las líneas `PASS`.
- Configuración y CI: `.config/nextest.toml` corta a los 120 s y `ci.yml` instala nextest 0.9.154.
- Documentación: ADR-0062 y `docs/desarrollo.md`.

## Archivos afectados

`xtask/src/verify.rs`, `.config/nextest.toml`, `.github/workflows/ci.yml`, `docs/adr/0062-pruebas-con-cargo-nextest.md`,
`docs/adr/README.md`, `docs/desarrollo.md`, `docs/estado.md`, `docs/frentes-hechos.md` y este archivo.

## Verificación

- `cargo fmt --all --check`.
- No ejecutados, a petición del autor: compilación, `clippy`, pruebas, `verify`, `docs-check`, `arch-check`, `deny`
  y `machete`.

## Riesgos

nextest ejecuta cada prueba en un proceso propio: puede destapar pruebas que dependían de compartir estado.

## Firma

Firmado: Claude-D · 2026-12-31 · base 268777d · parches 0001 a 0003 · parcial: falta ejecutar `verify`
