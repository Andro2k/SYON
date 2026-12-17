# ADR-0053: Icono de bandeja en Windows

- Estado: Aceptado
- Fecha: 2026-12-16

## Contexto

El ADR-0044 dejó el segundo plano como minimizar, sin icono de bandeja, porque pedía una dependencia
nueva. La persona pidió tener SYON entre los iconos ocultos de Windows.

## Decisión

`syon-ui` usa `tray-icon` 0.27 (MIT o Apache-2.0), sin sus funciones por defecto y solo en Windows. El
icono es el recurso 1 del ejecutable; un clic abre la ventana y el menú ofrece «Abrir SYON» y «Salir»,
que pide la confirmación de siempre.

## Alternativas

- `Shell_NotifyIconW` con `windows-sys`: exige `unsafe`, que el espacio de trabajo prohíbe.
- Linux: `tray-icon` pide GTK o un servicio D-Bus aparte; queda fuera.

## Consecuencias

El segundo plano sigue minimizando: la ventana continúa en la barra de tareas. Ocultarla del todo es
otra decisión, porque GPUI no lo ofrece en Windows.
