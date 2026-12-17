# WT-0.9.0_108 · Icono de SYON en la bandeja de Windows

Agente: Claude-C

## Contexto
SYON no aparecía entre los iconos ocultos de Windows.

## Cambios por capa
- `syon-ui`: `tray.rs` crea el icono con «Abrir SYON» y «Salir»; un clic abre la ventana.
- `assets/i18n`: `app-tray-open` y `app-tray-quit`.
- `docs`: ADR-0053 y la dependencia `tray-icon` en `deps.md`.

## Verificación
`cargo clippy -p syon-ui --all-targets -- -D warnings` en Linux y el módulo de bandeja compilado aparte
para `x86_64-pc-windows-msvc`. Sin probar en Windows, y sin `cargo deny`.
