# WT-0.11.2_03: organizar la pantalla de Ajustes

## Contexto

En ventanas anchas cada control quedaba lejos de su texto, las secciones no se distinguían y el servidor de
overlays apilaba interruptor, puerto y token en una sola fila. El autor pidió organizarla tomando como
referencia los ajustes de Obsidian.

## Cambios por capa

Solo interfaz (`syon-ui`):

- Columna centrada de 760 px como máximo, con cada grupo en una tarjeta y una línea entre filas.
- Conexiones, webhooks, la cabecera de «Acerca de» y el aviso de derechos no llevan tarjeta exterior.
- El servidor de overlays son tres filas: encendido, puerto y token. El aviso de reinicio va al pie del grupo.
- «Salir» y «Ver ahora» miden lo mismo que los demás botones de acción.
- Se fija el idioma de los componentes de GPUI Kit: el buscador mostraba «Search...» en español.
- Textos: nuevas `overlay-server-token-row` y `overlay-server-token-row-description`; se quita
  `overlay-server-enabled`.

Mientras se busca en Ajustes, las líneas entre filas se ocultan.

## Parches

1. `docs(estado)`: reservar el frente.
2. `refactor(ui)`: la pantalla.
3. `docs(walkthrough)`: este cierre.

## Archivos afectados

`crates/syon-ui/src/views/settings.rs`, `crates/syon-ui/src/views/overlay_server.rs`,
`crates/syon-ui/src/appearance.rs`, `assets/i18n/{es,en}/settings.ftl`, `docs/estado.md`, `docs/frentes-hechos.md` y este archivo.

## Verificación

- `cargo fmt --all --check`: en verde.
- No ejecutadas, a petición del autor: `clippy`, `test`, `docs-check`, `arch-check` y `verify`. El cambio no se ha
  compilado.

## Riesgos conocidos

- Sin compilar ni ver en pantalla: ancho, contraste de las tarjetas y líneas quedan por revisar en cada tema.

## Nota propuesta para la versión

- Ajustes se ve más ordenado: secciones en tarjetas, una columna centrada y el servidor de overlays en filas separadas.

## Firma

Firmado: Claude-B · 2026-12-24 · base fbb5175 · parches 0001 a 0003 · parcial: falta compilar y probar, anotado en `docs/estado.md`
