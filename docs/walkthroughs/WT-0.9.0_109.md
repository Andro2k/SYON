# WT-0.9.0_109: P80, P107, P74 y P106

## Contexto

El autor pidió los cuatro pendientes libres y dejó para sí las pruebas pesadas. Base: `887d2bb`.

## Cambios por capa

- **P80 (`syon-ui`, `assets`):** texto en el chat vacío, etiqueta accesible en los interruptores de comando y un solo
  `platform_name`. El icono, el título repetido, el color de error, las reglas y el README ya estaban resueltos.
- **P107 (`xtask`):** `package` genera `LICENCIAS-DE-TERCEROS.txt`.
- **P74 (`syon-ui`):** historial con atrás y adelante. El resto pasa a P113.
- **P106 (`syon-app`, `syon-update-github`):** descarga con firma minisign, ADR-0054. El resto pasa a P114.

## Parches

0001 reserva; 0002 P80; 0003 P107; 0004 P74; 0005 P106; 0006 este cierre.

## Archivos afectados

Los crates anteriores, `Cargo.toml`, `Cargo.lock`, `assets/i18n/es/`, `packaging/windows/README.md` y `docs/`.

## Verificación

- `cargo fmt --all --check`, `docs-check` y `arch-check`: correctos.
- `clippy` y pruebas de `xtask`, `syon-app` y `syon-update-github`: correctos.
- Compilación y pruebas de `syon-ui` y `syon-engine`, `verify`, `deny` y `machete`: no ejecutado: lo ejecuta el autor.

## Riesgos conocidos

- Los cambios de `syon-ui` no se compilaron.
- La descarga no se probó contra GitHub ni con una firma hecha por el programa `minisign`.
- Los avisos de sherpa-onnx y ONNX Runtime nombran su licencia y repositorio, sin el texto completo.

## Firma

Firmado: Claude-B · 2026-12-17 · base 887d2bb · parches 0001 a 0006 · concluido
