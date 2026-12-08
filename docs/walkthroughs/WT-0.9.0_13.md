# WT-0.9.0_13 — Barra de título en Linux sin decoración de servidor

Agente: Claude-B. Estado: **sin compilar ni probar** (lo verifica el autor).

## Contexto

En Linux la ventana salía sin barra de título ni botones de minimizar, maximizar y cerrar; en Windows sí los tenía.
`WindowOptions` no pide un modo, así que GPUI pide decoración de servidor. Si el compositor Wayland no ofrece
`xdg-decoration` (el caso de GNOME), `gpui-pre-linux` cae a decoración de cliente y la aplicación debe dibujar la barra,
cosa que SYON no hacía.

## Cambios

- `crates/syon-ui/src/shell.rs`: dibuja el `TitleBar` de GPUI Kit solo si `window.window_decorations()` es `Client`.
  Windows, macOS y los escritorios con decoración de servidor no cambian.
- El botón de cerrar de esa barra llama a `confirm_exit`; por defecto `TitleBar` cierra sin preguntar.
- `crates/syon-ui/src/app.rs`: `confirm_exit` y `WINDOW_TITLE` pasan a `pub(crate)`.
- El borde y el redimensionado con decoración de cliente ya los pone el `Root` de GPUI Kit.

## Verificación

Revisado contra el código de `gpui-pre-linux` 0.3.15 y `gpui-component` 0.12.0. No se ejecutó `fmt`, `check`, `clippy`
ni pruebas: el entorno no tiene el toolchain. Falta mirar en Linux: botones, arrastrar, doble clic para maximizar,
redimensionar desde los bordes y el aviso al cerrar.
