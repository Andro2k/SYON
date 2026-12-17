# WT-0.9.0_105: README y guía de desarrollo

## Contexto

El autor pidió actualizar el README principal y los demás, y un documento para desarrolladores sobre herramientas,
evaluación y despliegue. Base: `447e5ec`.

## Cambios por capa

- **README principal:** funciones, arranque con `syon ui`, credenciales y conexión; el detalle pasa a la guía.
- **Guía:** `docs/desarrollo.md`, enlazada desde el README y `AGENTS.md`.
- **README de crates:** `syon`, `syon-engine`, `syon-app`, `syon-domain`, `syon-assets-http` y `syon-storage-toml`.
- **Otros:** bases de datos en `AGENTS.md` y versión de sherpa-onnx en `docs/deps.md`.

## Parches

0001 reserva; 0002 guía; 0003 README principal; 0004 README de crates; 0005 este cierre.

## Archivos afectados

`README.md`, `AGENTS.md`, `docs/desarrollo.md`, `docs/deps.md`, `docs/estado.md`, `docs/frentes-hechos.md`, los seis
README de crates citados y este walkthrough.

## Verificación

- `cargo xtask docs-check` y `arch-check`: sin problemas.
- Compilación, pruebas, `clippy`, `verify`, `deny` y `machete`: no ejecutado; solo cambia documentación.
- Los comandos y variables se contrastaron con el código y los workflows. La preparación del entorno y el empaquetado
  no se ejecutaron.

## Riesgos conocidos

Los README de los demás crates se revisaron buscando afirmaciones desfasadas, no línea por línea.

## Firma

Firmado: Claude-B · 2026-12-16 · base 447e5ec · parches 0001 a 0005 · concluido
