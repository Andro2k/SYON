# WT-0.5.0_06: aceptar recompensas y decidir SQLite

## Contexto

El autor aceptó el diseño 008 el 2026-11-30 y eligió SQLite para las asociaciones, como en MiniKick.
También confirmó el resto de las propuestas D2 a D7.

## Cambios

- `docs/designs/008-recompensas.md`: estado `Aceptado`, D1 a D7 registrados como acuerdos, almacenamiento
  en `rewards.sqlite3` mediante el futuro adaptador `syon-storage-sqlite`, criterio de salida y plan ajustados.
- `docs/adr/0023-almacen-sqlite-para-recompensas.md`: registra el formato y sus consecuencias. La biblioteca
  Rust queda para un ADR previo a su incorporación.
- Índices de ADR y diseños, paridad y estado sincronizados; P27 queda hecho y P28 libre.

## Parches

- No se pudieron crear commits ni exportar parches `git format-patch`: el entorno denegó la escritura de
  `.git/index` (`Permission denied`). La exportación queda anotada en P32; los documentos están en el árbol
  de trabajo.

## Archivos afectados

- `docs/designs/008-recompensas.md`
- `docs/designs/README.md`
- `docs/adr/0023-almacen-sqlite-para-recompensas.md`
- `docs/adr/README.md`
- `docs/requirements/paridad.md`
- `docs/estado.md`
- `docs/walkthroughs/WT-0.5.0_06.md`

## Verificación

- `cargo xtask docs-check`: correcto (`docs-check: sin problemas`).
- `git diff --check`: correcto.
- No se ejecutaron pruebas; el cambio solo modifica documentación.

## Riesgos conocidos

- La biblioteca SQLite de Rust aún no se ha elegido. Su selección requiere ADR, fila en `docs/deps.md` y
  revisión con `cargo deny` antes de añadir la dependencia.
- La exportación de cambios a parches queda pendiente en P32 por los permisos de `.git/index`.

## Firma

Firmado: Codex-V · 2026-11-30 · base 1eb38cd · sin parches · parcial: exportación pendiente en P32 por permisos de `.git/index`
