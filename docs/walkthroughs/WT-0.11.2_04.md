# WT-0.11.2_04: notificaciones en una ventanita

## Contexto

El historial de avisos ocupaba una pantalla entera. El autor pidió una ventanita desplegable, como un centro de
actividades, que no crezca sin límite con muchos avisos.

## Cambios por capa

Solo interfaz (`syon-ui`):

- Una campana en la barra superior abre el panel; un clic fuera lo cierra.
- El panel mide 360 px de ancho y la lista 400 px de alto como máximo, con barra de desplazamiento.
- Cada aviso se quita con un botón «×» y «Vaciar todas» sigue en la cabecera.
- Se quita el destino `Notifications` de la barra lateral y del historial de navegación.
- Textos sin uso borrados: `nav-notifications`, `notifications-lead`, `notifications-count` y
  `notifications-empty-lead`.

## Parches

1. `docs(estado)`: reservar el frente.
2. `refactor(ui)`: la ventanita.
3. `docs(walkthrough)`: este cierre.

## Archivos afectados

`crates/syon-ui/src/{shell.rs,router.rs}`, `crates/syon-ui/src/views/{notifications.rs,welcome.rs}`,
`assets/i18n/{es,en}/{notifications.ftl,nav.ftl}`, `docs/estado.md`, `docs/frentes-hechos.md` y este archivo.

## Verificación

- `cargo fmt --all --check`: en verde.
- No ejecutadas, a petición del autor: `clippy`, `test`, `docs-check`, `arch-check` y `verify`. El cambio no se ha
  compilado.

## Riesgos conocidos

- Sin compilar ni ver en pantalla.

## Nota propuesta para la versión

- Las notificaciones se abren desde la campana de la barra superior, sin salir de la pantalla en la que estás.

## Firma

Firmado: Claude-B · 2026-12-24 · base c3c1cb7 · parches 0001 a 0003 · parcial: falta compilar y probar, anotado en `docs/estado.md`
