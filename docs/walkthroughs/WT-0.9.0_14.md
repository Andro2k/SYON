# WT-0.9.0_14 — El tema sigue al del sistema también en Linux

Agente: Claude-B. Estado: **sin compilar ni probar** (lo verifica el autor).

## Contexto

Con el sistema en oscuro, SYON salía en claro en Linux y en oscuro en Windows. `gpui-pre-linux` arranca con la
apariencia `Light` y recibe la real de forma asíncrona desde el portal XDG. `app.rs` solo llamaba a
`Theme::sync_system_appearance` al abrir la ventana, antes de que llegara.

## Cambios

- `crates/syon-ui/src/app.rs`: `observe_window_appearance` vuelve a sincronizar el tema cada vez que cambia (D6 del
  diseño 016).

## Verificación

Contrastado con el código de `gpui-pre` y `gpui-pre-linux` 0.3.15. No se compiló ni probó. Falta mirar en Linux el
arranque en oscuro y el cambio de tema con la aplicación abierta.
