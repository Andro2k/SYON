# WT-0.10.0_03: buscar actualizaciones desde Ajustes

## Contexto

El autor pidió la opción de actualización en Ajustes sobre `ui/design-system`.

## Cambios por capa

- **`syon-app`:** puerto `UpdateSource` y comparación de versiones.
- **`syon-update-github` (nuevo):** consulta `releases/latest`; solo acepta páginas del repositorio.
- **`syon-engine`:** servicio `Updates`.
- **`syon-ui`:** fila «Actualizaciones» en Ajustes → Acerca de, con «Buscar» y «Descargar».
- **`xtask`:** `arch-check` reconoce el prefijo `syon-update-`.

No hay dependencias externas nuevas.

## Alcance

La consulta es manual y «Descargar» abre la página del release en el navegador. Faltan la consulta al abrir con su
ajuste (D3), la descarga verificada con la firma minisign (D4) y la ejecución del instalador.

## Archivos afectados

`crates/syon-app/src/{lib,update}.rs`, `crates/syon-update-github/`, `crates/syon-engine/src/{lib,engine,updates}.rs`,
`crates/syon-ui/src/{bridge,models}.rs`, `crates/syon-ui/src/views/settings.rs`, `assets/i18n/es/settings.ftl`,
`xtask/src/arch_check.rs`, `AGENTS.md` y `docs/deps.md`.

## Verificación

Solo `cargo fmt --all --check` y `cargo xtask docs-check`. **No se compiló ni se probó**: el autor pidió no hacer
pruebas largas y las ejecuta él.

## Firma

Firmado: Claude-B · 2026-12-14 · base ui/design-system · parches 0001 y 0002 · falta compilar y probar
