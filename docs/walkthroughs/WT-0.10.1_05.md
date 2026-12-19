# WT-0.10.1_05: reproductor del Panel siempre visible y con más controles

## Contexto

El widget del reproductor del Panel se sustituía por un aviso cuando no sonaba nada y no tenía los controles que el
reproductor de Música ganó en WT-0.10.1_02. El autor pidió dejarlo vacío, como «Sonando ahora», y actualizarlo.
Base: `8ec60cc`.

## Cambios por capa

- **`syon-ui` (`views/dashboard.rs`):** `player()` ya no sale antes si no hay pista. Sin ella muestra la carátula vacía y el
  texto `music-nothing-playing`, con pausa y salto apagados. Con o sin pista suma anterior, aleatorio (resaltado si está
  activo) y repetir (icono de «repetir una» en ese modo). Los controles dependen del hueco: anterior, pausa y salto siempre;
  aleatorio y repetir desde 230 px de ancho de la columna de información; el volumen desde 440 px (antes, 240 px).

## Parches

0001 reserva el frente, 0002 el cambio y 0003 este cierre.

## Archivos afectados

`crates/syon-ui/src/views/dashboard.rs` y `docs/`.

## Verificación

- `cargo fmt --all --check`, `clippy`, `test`, `docs-check`, `arch-check`, `deny` y `machete`: no ejecutados: el entorno de
  este trabajo no tiene la cadena de Rust y las pruebas las ejecuta el autor.
- Sin pruebas nuevas: es código de interfaz.

## Riesgos conocidos

- No compilado ni visto en pantalla.
- El widget no lleva el botón de añadir a una playlist: el Panel no carga la biblioteca de playlists. Pendiente si se quiere.
- Los umbrales de 230 y 440 px son aproximados; con el volumen más tarde que antes, en huecos medianos desaparece.

## Firma

Firmado: Claude-C · 2026-12-17 · base 8ec60cc · concluido
