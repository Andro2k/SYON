# syon-ui

Interfaz gráfica de SYON (F9) con [GPUI Kit](../../docs/adr/0036-gpui-kit-para-la-interfaz.md). Es otra forma de usar el
mismo engine que la TUI del binario: recibe un `Engine` ya arrancado y abre la ventana. Solo depende de
[`syon-engine`](../syon-engine/README.md); el binario `syon` la arranca con `syon ui`. El diseño completo está en el
[diseño 016](../../docs/designs/016-interfaz-gpui-kit.md).

## Estado

`syon_ui::run(engine)` abre una ventana con el título «SYON» y termina al cerrar la última ventana; el engine vive
mientras la ventana siga abierta. Por ahora la ventana muestra el **spike de F9** (`src/spike/`, temporal): una lista
virtualizada con 10 000 mensajes sintéticos, un campo de texto, iconos Lucide, la tipografía Meslo y un botón que abre la
dirección de los overlays en el navegador. Para ver Meslo hay que dejar `MesloLGSNerdFont-Regular.ttf` en
`crates/syon-ui/assets/fonts/` o apuntar la variable `SYON_UI_FONT` al archivo; el repositorio no la incluye hasta revisar
su licencia. El puente con el bus, los modelos y las vistas llegan en los parches siguientes.

## Estructura prevista

Cuatro capas internas, como módulos y no como crates: `app` (arranque, el único sitio que abre la aplicación), `bridge`
(consumidor del bus con cola acotada), `models` (el estado que se dibuja) y `views` (una por pantalla).

## Dependencias de sistema

En Linux, GPUI pide las bibliotecas de desarrollo de teclado, ventanas, tipografías y gráficos: `libxkbcommon-dev`,
`libxkbcommon-x11-dev`, `libwayland-dev`, `libx11-xcb-dev`, `libxcb1-dev`, `libfontconfig-dev`, `libfreetype-dev` y
`libvulkan-dev` (la lista que usa la CI de Ubuntu). Requiere Rust 1.100 o más.
