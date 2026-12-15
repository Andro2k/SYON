# WT-0.10.0_02: versión única, instalador de Windows y workflows de release

## Contexto

El autor aceptó la distribución (diseño 020) y SignPath no concedió la firma. Base: `0ae9983` de `dist/installer`.

## Cambios por capa

- **Documentos:** diseño 019 renumerado a 020 (el 019 lo usa Registro en `ui/design-system`), ADR-0050 aceptado y
  README sin SignPath.
- **Workspace:** versión única `0.10.0`; en `Cargo.lock` solo cambian las versiones propias.
- **`xtask`:** `cargo xtask package` prepara los archivos, compila el instalador y escribe `SHA256SUMS`.
- **`packaging/windows`:** guion de Inno Setup.
- **CI:** `release.yml` y `modelo-voz.yml`.

## Desviaciones del diseño

El modelo se descarga desde `[Code]` y no desde `[Files]`, para que un fallo de red no impida instalar. La lista se
genera desde el manifiesto en lugar de compararse con el guion en una prueba.

## Archivos afectados

`Cargo.toml` de la raíz y de los crates, `Cargo.lock`, `README.md`, `xtask/src/{main,package}.rs`, `packaging/windows/`,
`.github/workflows/{release,modelo-voz}.yml` y la documentación de F10.

## Verificación

- `cargo fmt --all --check`, `clippy -p xtask -D warnings`, `test -p xtask`, `docs-check` y `arch-check`.
- `actionlint` sobre los dos workflows nuevos.
- Empaquetado de prueba con archivos y un compilador falsos.
- El script de `modelo-voz.yml`, contra el archivo oficial de sherpa-onnx: los ocho archivos coinciden.
- No ejecutados: el guion de Inno Setup (Wine falla en el entorno de trabajo), los workflows en GitHub, ni `clippy` y
  `test` de los demás crates.

## Riesgos conocidos

El guion de Inno Setup no se ha compilado nunca. No hay avisos de licencias de terceros (P107).

## Firma

Firmado: Claude-B · 2026-12-14 · base 0ae9983 · parches 0001 a 0005 · concluido
