# ADR-0038: Icono del ejecutable en Windows con `embed-resource`

- Estado: Propuesta (la acepta el autor)
- Fecha: 2026-12-07

> Nota: [ADR-0041](0041-recursos-de-la-aplicacion-en-assets.md) movió los recursos a `assets/`; las rutas de este documento son las anteriores.

## Contexto

El autor pidió poner el icono de la aplicación (`.github/images/Icono App 1024.png`). En Windows el icono de la ventana,
el de la barra de tareas y el del Explorador salen de un recurso dentro del `.exe`. Se comprobó en el código de
`gpui-pre-windows` 0.3.15 (`platform.rs`) que GPUI carga el icono de la ventana con `LoadImageW` sobre el recurso
número 1 del ejecutable, y que no ofrece una opción en `WindowOptions` para darle otro.

## Decisión

`crates/syon/build.rs` incrusta `crates/syon/assets/icon.ico` (el PNG de 1024 px reducido a 16, 24, 32, 48, 64, 128 y 256 px)
con `crates/syon/syon.rc` (`1 ICON "assets/icon.ico"`), usando `embed-resource` `=3.0.12`. La dependencia es de
compilación y solo de Windows (`[target.'cfg(windows)'.build-dependencies]`), así que no entra en las compilaciones de
Linux. Ya estaba en el árbol porque la usa `gpui-pre`. Si falta `rc.exe` o `windres`, el icono no se incrusta y la
compilación continúa (`manifest_optional`).

## Alternativas

- `winresource`: hace lo mismo con otra API y sería una dependencia más.
- Cargar el icono en tiempo de ejecución: GPUI no lo permite hoy.

## Consecuencias

- El mismo recurso sirve para el Explorador, la barra de tareas y la ventana de `syon` y de `syon ui`.
- Si el icono cambia, hay que regenerar el `.ico` a mano desde el PNG; no hay paso automático.
- En Linux y macOS no cambia nada.
