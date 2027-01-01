# WT-0.11.3_06 · Estadísticas de YouTube y recarga de overlays con OBS

## Contexto

El Panel no contaba los mensajes de YouTube y su fila quedaba distinta. Los overlays se quedaban en blanco si OBS los
cargaba sin que SYON respondiera.

## Cambios por capa

- Interfaz: YouTube cuenta en los totales, los porcentajes y la gráfica; fila igual a las demás; tarjeta «OBS» en
  Ajustes → Conexiones.
- OBS (diseño 032, ADR-0061): crate `syon-overlay-obs`, `obs.toml` y enlace en el engine.

Líneas propuestas para las notas de la 0.11.3: «Los mensajes de YouTube ya salen en las estadísticas» y «SYON puede
recargar solo los overlays de OBS (Ajustes → Conexiones → OBS)».

## Archivos

`syon-app`, `syon-storage-credentials`, `syon-overlay-obs` (nuevo), `syon-engine`, `syon-ui`, `assets/i18n`,
`Cargo.toml`, `Cargo.lock`, `AGENTS.md` y `docs/`.

## Verificación

- `cargo fmt --all --check`.
- No ejecutado, lo ejecuta el autor: `clippy`, pruebas, `docs-check`, `arch-check` y `verify`.

## Riesgos conocidos

- Nada se compiló ni se probó, tampoco contra un OBS real.

## Firma

Firmado: Claude-B · 2026-12-31 · base 89a38aa · parches 0001 a 0007 · parcial: falta compilar y probar (anotado en docs/estado.md)
