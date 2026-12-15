# WT-0.9.0_90: imágenes del instalador en modo oscuro

## Contexto

El instalador generado solo mostraba el fondo: la columna lateral y el icono eran los de Inno Setup. Las capturas del
autor están en modo oscuro. Base: `071e0c0`.

## Causa

Con `WizardStyle=modern dynamic`, el modo oscuro de Windows usa `WizardImageFileDynamicDark` y
`WizardSmallImageFileDynamicDark`; si no existen, pone las imágenes propias de Inno Setup. El fondo sí se veía
porque su variante ya estaba. Está descrito en el [historial de Inno Setup 6.6](https://jrsoftware.org/files/is6-whatsnew.htm).

## Cambios

`packaging/windows/syon.iss` asigna `lateral.png` e `icono.png` también a las dos variantes `DynamicDark`.
`packaging/windows/images/README.md` lo explica.

## Verificación

Solo `cargo xtask docs-check`. **El guion no se ha compilado**: no hay Inno Setup disponible en el entorno de trabajo.
Se prueba generando el instalador con *Actions → release → Run workflow* y abriéndolo con Windows en modo oscuro.

## Firma

Firmado: Claude-B · 2026-12-15 · base 071e0c0 · parche 0001 · falta probar
