# WT-0.11.3_07 · Preparar la versión 0.11.3

## Contexto

El autor aplicó los cambios de la 0.11.3, informó que no dieron errores y pidió el release.

## Cambios por capa

- Distribución: versión 0.11.3 en `Cargo.toml` y `Cargo.lock`; notas en `docs/releases/v0.11.3.md`.

## Archivos

`Cargo.toml`, `Cargo.lock`, `docs/releases/v0.11.3.md`, `docs/estado.md`.

## Verificación

- `cargo metadata --locked --offline`.
- No ejecutado: compilación, pruebas y `verify`; los ejecuta el autor y la CI.

## Riesgos conocidos

- La 0.11.3 trae funciones nuevas, que según `AGENTS.md` irían en una 0.12.0; se publica como 0.11.3 por decisión del autor.

## Firma

Firmado: Claude-B · 2026-12-31 · base fc56e07 · parches 0001 a 0003 · parcial: falta la CI, mezclar en master y publicar (anotado en docs/estado.md)
