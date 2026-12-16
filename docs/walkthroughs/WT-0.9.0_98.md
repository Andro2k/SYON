# WT-0.9.0_98: tamaño del overlay de música desde la aplicación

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
