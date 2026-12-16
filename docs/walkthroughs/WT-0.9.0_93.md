# WT-0.9.0_93: pantalla de Voz con las mismas tarjetas en los tres motores

## Contexto

El autor pidió ordenar la pantalla de Voz: interruptores acomodados, selector de motor con tarjetas grandes, voces
iguales en los tres motores con botones de solo icono y un único aviso. Diseño: [025](../designs/025-pantalla-de-voz.md).
Base: `08d58d3`.

## Cambios por capa

- **`syon-ui` (`views/voice.rs`):** los interruptores van en una tarjeta; el motor se elige con una tarjeta por motor;
  las voces de Supertonic, Windows y Edge usan la misma tarjeta (`VoiceTile`) con botones de icono (probar, usar,
  quitar, descargar) y la elegida se marca; el aviso es uno solo.
- **`syon-ui` (`assets.rs`):** se incrusta el icono de descargar.
- **Textos (`voice.ftl`):** nombres de las voces del modelo, título de «Voces disponibles» y el aviso de Edge separado
  de su descripción.
- **Documentos:** diseño 025, y dos arreglos de orden: `WT-0.9.0_89` tenía dos documentos y el de la auditoría de Edge
  pasa a `WT-0.9.0_92`; el índice de diseños repetía la 022.

## Archivos afectados

`crates/syon-ui/src/views/voice.rs`, `crates/syon-ui/src/assets.rs`, `assets/i18n/es/voice.ftl`,
`docs/designs/025-pantalla-de-voz.md`, `docs/designs/README.md`, `docs/estado.md` y los walkthroughs 89, 92 y este.

## Verificación

Solo `cargo fmt --all --check` y `cargo xtask docs-check`. **No se compiló ni se probó**: el autor ejecuta las
pruebas. Hay que mirar la pantalla en los tres motores: tarjetas, marca de la voz elegida, botones de icono con su
ayuda y el aviso único.

## Riesgos conocidos

Es código de interfaz sin compilar. Las voces de Edge pueden ser muchas y se dibujan todas.

## Firma

Firmado: Claude-B · 2026-12-15 · base 08d58d3 · parches 0001 a 0003 · falta compilar y probar
