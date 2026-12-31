# WT-0.11.3_01: mejoras visuales en Voz, Widgets y Panel

## Contexto

El autor compartió capturas de las tres pantallas y pidió mejorarlas.

## Cambios

Solo cambia la capa de interfaz (`syon-ui`) y sus textos.

- Voz: el botón con check pasa a decir «Usar», las tarjetas van en una fila, el código de idioma se
  muestra como país y las voces de Windows y Edge tienen buscador, que ignora tildes.
- Widgets: se quitan las sugerencias y la etiqueta «Activo / Inactivo»; la descripción usa dos líneas.
- Panel: la disposición de partida es más baja y la barra de cada plataforma no se dibuja sin mensajes.
  La disposición ya guardada no cambia.

## Desviaciones

- La voz se sigue eligiendo con un botón y no pulsando la tarjeta, para no perder el manejo con teclado.
- Los widgets conservan el icono grande: una miniatura real queda fuera de este frente.
- El Panel no cambia de altura según haya datos, porque pisaría la disposición del usuario.

## Archivos afectados

`crates/syon-ui/src/views/{voice,widgets,dashboard}.rs`, `assets/i18n/{es,en}/{voice,widgets}.ftl`,
`docs/estado.md`, `docs/frentes-hechos.md` y este archivo.

## Verificación

- `cargo fmt --all --check`.
- No ejecutados, a petición del autor: compilación, `clippy`, pruebas, `docs-check`, `arch-check`,
  `deny` y `machete`.

## Riesgos conocidos

El código no se ha compilado ni visto en pantalla. La prueba nueva del buscador no se ha ejecutado.

## Línea para las notas de la 0.11.3

La pantalla de Voz tiene buscador y es más compacta; Widgets y Panel se ven más limpios.

## Firma

Firmado: Claude-D · 2026-12-31 · base 05df8cd · parches 0001 a 0005 · parcial: compilar y probar
