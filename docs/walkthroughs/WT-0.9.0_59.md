# WT-0.9.0_59 — Vista previa de los medios en Recompensas

## Contexto

Las tarjetas solo enseñaban un icono. El autor pidió ver el vídeo elegido y aceptó sacar la
miniatura con `ffmpeg` como dependencia opcional. Base: `a89bcd9`.

## Cambios

- `syon-engine/src/thumbnails.rs` (nuevo): fotograma del segundo 1 (o el 0) a 640 px, guardado en
  `~/.SYON/cache/thumbnails`; límite de 20 s. `Engine::fetch_video_thumbnail`.
- `syon-ui`: `ThumbnailsModel`, `UiMessage::Thumbnail` y `EngineBridge::fetch_thumbnails`.
- `syon-ui/src/views/rewards.rs`: portada en las tarjetas (imagen o miniatura) y vista previa en el
  formulario. Sin miniatura o si la imagen no carga se ve el icono.

## Límites

- Sin `ffmpeg` en el `PATH`, los vídeos siguen con icono. Tras instalarlo hay que reiniciar SYON.
- La extracción vive en el engine, sin puerto en `syon-app`: si aparece un segundo método, conviene
  separarla en un adaptador.

## Verificación

Solo `cargo fmt --all --check`. Sin compilar ni probar: a cargo del autor.
