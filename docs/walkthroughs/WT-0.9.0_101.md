# WT-0.9.0_101: documentos con número repetido

## Contexto

El autor reportó que las IAs se cruzan y entregan walkthroughs con el mismo número. Los archivos 85, 86 y 92 tenían dos
documentos cada uno, el 09 de la pantalla de conexiones estaba sobrescrito y había dos diseños 025. Base: `5f70b4b`.

## Cambios por capa

- **Walkthroughs:** música pasa de 85 a 97, su tamaño de 86 a 98, los widgets de datos de 92 a 99 y conexiones se
  restaura desde `66eaa32` como 100. Panel, voz, la auditoría de Edge y el ruido de GPUI conservan su número.
- **Diseños:** widgets de datos pasa de 025 a 026.
- **Estado:** se quita la fila repetida de F10 (diseño 019) y se une la tabla de pendientes.
- **xtask:** `docs-check` rechaza números de diseño o ADR repetidos, archivos con dos títulos, walkthroughs cuyo título
  no coincide con el nombre y `P#` repetidos.
- **AGENTS.md:** sección «Numeración y documentos únicos».

## Parches

0001 reserva; 0002 separación de walkthroughs; 0003 diseño 026; 0004 estado; 0005 `docs-check`; 0006 reglas; 0007 este
cierre.

## Archivos afectados

`AGENTS.md`, `xtask/src/docs_check.rs`, `docs/estado.md`, `docs/frentes-hechos.md`, `docs/designs/` (README y 026) y
`docs/walkthroughs/` (09, 11, 85, 86, 92 y 97 a 101).

## Verificación

- `cargo fmt --all --check`, `clippy -p xtask --all-targets --locked -D warnings`: correctos.
- `cargo test -p xtask --locked`: 49 pruebas correctas.
- `cargo xtask docs-check` y `arch-check`: sin problemas.
- `cargo xtask verify`, pruebas del workspace, `deny` y `machete`: no ejecutado: lo ejecuta el autor.

## Riesgos conocidos

- `docs-check` no detecta un documento sobrescrito por otro con el título correcto.
- Dos ramas sin publicar aún pueden tomar el mismo número; el choque aparece al integrarlas.
- Los mensajes de commit antiguos siguen citando los números anteriores.

## Firma

Firmado: Claude-B · 2026-12-16 · base 5f70b4b · parches 0001 a 0007 · concluido
