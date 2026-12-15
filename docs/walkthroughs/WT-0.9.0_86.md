# WT-0.9.0_86: tamaño del overlay de música desde la aplicación

## Contexto

Segundo parche del [diseño 023](../designs/023-overlay-de-musica.md): el tamaño ya no depende de la URL.

## Cambios por capa

- Aplicación: `OverlayMusicSettings` y el evento `MusicConfig`.
- Adaptadores: `[overlay.music]` en TOML, JSON y página (la URL con `layout=` sigue mandando).
- Motor: publica el tamaño al arrancar y al guardar.
- Interfaz: cuatro botones de tamaño en la pantalla de Música.

## Parches

0007 overlay, 0008 interfaz, 0009 este walkthrough.

## Archivos afectados

`crates/syon-{app,storage-toml,overlay-http,engine,ui}`, `assets/i18n/es/music.ftl`, `docs/`.

## Verificación

- `rustfmt` sobre los archivos de Rust tocados: correcto.
- Compilación, clippy, pruebas, `cargo xtask verify` y OBS: no ejecutado: lo ejecuta el autor.

## Riesgos conocidos

Sin compilar. Un `settings.toml` sin `[overlay.music]` carga con el tamaño ancho.

## Firma
Firmado: Claude-D · 2026-12-15 · base 0f4ea26 · parches 0007 a 0009 · sin verificar
# WT-0.9.0_86: velocidad y pasos de la voz, y propuesta de motor ligero

## Contexto

El autor no podía cambiar los pasos desde la interfaz para medir el coste, y quiere una alternativa a Supertonic.

## Cambios por capa

- `syon-tts-supertonic`: velocidad y pasos viajan con la voz elegida y se aplican a la frase siguiente. El registro
  anota caracteres, milisegundos y pasos de cada frase, sin el texto.
- `syon-engine`: `save_tts_tuning` y aplicación al recargar.
- `syon-ui`: dos deslizadores en Voz; se guarda al soltar.
- Documentación: diseño 022 y ADR-0051, pendientes de revisión. No hay código del motor de Windows.

## Verificación

`cargo fmt --check`, `cargo clippy -p syon-ui -p syon-engine -p syon-tts-supertonic --all-targets -- -D warnings` y
`cargo xtask docs-check`. No se ejecutaron pruebas ni se midió la voz.

Firmado: Claude-C · 2026-12-14 · base 1c98457 · parches 0001 y 0002 · parcial: falta medir (P109) y aceptar el diseño (P110)
