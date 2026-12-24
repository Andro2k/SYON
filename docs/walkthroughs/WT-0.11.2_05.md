# WT-0.11.2_05: avisos alineados y confirmaciones

## Contexto

Los avisos emergentes salían más abajo y más adentro que la ventanita de notificaciones, y los diálogos de
confirmación se veían planos. El autor pidió alinear lo primero y mejorar lo segundo.

## Cambios por capa

Solo interfaz (`syon-ui`):

- Los avisos y la ventanita comparten ancho (384 px) y posición bajo la campana, también con barra de título propia.
- `confirm.rs` da el aspecto común: centrado, 440 px, icono sobre un círculo del color de peligro y botón rojo.
- Lo usan salir, borrar comandos, recompensas, listas, webhooks y temporizadores, y regenerar el token.

## Parches

1. `docs(estado)`: reservar el frente.
2. `refactor(ui)`: los cambios.
3. `docs(walkthrough)`: este cierre.

## Archivos afectados

`crates/syon-ui/src/{app.rs,confirm.rs,lib.rs,shell.rs}`,
`crates/syon-ui/src/views/{commands,rewards,playlist,webhooks,timers,overlay_server,notifications}.rs`,
`docs/estado.md`, `docs/frentes-hechos.md` y este archivo.

## Verificación

- `cargo fmt --all --check`: en verde.
- No ejecutadas, a petición del autor: `clippy`, `test`, `docs-check`, `arch-check` y `verify`. El cambio no se ha
  compilado.

## Riesgos conocidos

- La posición (36 px arriba y 12 px a la derecha) se midió sobre capturas: puede quedar a unos píxeles.

## Nota propuesta para la versión

- Los avisos salen alineados con las notificaciones y las confirmaciones tienen un diseño más claro.

## Firma

Firmado: Claude-B · 2026-12-24 · base 8a8e940 · parches 0001 a 0003 · parcial: falta compilar y probar, anotado en `docs/estado.md`
