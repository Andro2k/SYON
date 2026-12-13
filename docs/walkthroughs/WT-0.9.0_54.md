# WT-0.9.0_54: comando `!gif` en el chat de la interfaz

## Contexto

Pasos 1 a 4 del [diseño 017](../designs/017-gifs-de-giphy-en-el-chat.md), aceptado con D1 a D6.

## Cambios por capa

- `syon-app`: puerto `GifSearch` y tipos `GifConfig`, `GifRating` y `GifError`.
- `syon-storage-credentials`: lectura de `giphy.toml`.
- `syon-assets-http`: adaptador `HttpGifSearch`; usa `serde_json`, que ya estaba en el workspace.
- `syon-engine`: servicio de `!gif` con esperas y aviso `ChatGif`.
- `syon-ui`: GIF bajo el mensaje, con «Powered By GIPHY».

## Uso

Crear `giphy.toml` en la carpeta de datos, junto a `credentials.toml`, y reiniciar:

```toml
api_key = "tu_clave"
rating = "g"               # g, pg o pg-13
minimum_role = "everyone"  # everyone, subscriber, vip, moderator o broadcaster
```

## Desviaciones del diseño

- La configuración entera vive en `giphy.toml`, no en `[chat.gif]` de `settings.toml`.
- El engine anuncia el GIF por un canal propio y no como evento del bus, para no tocar el dominio.
- Si el archivo de la caché ya existe se hace la búsqueda igual: solo se ahorra la descarga.

## Verificación

`cargo fmt --all` aplicado. **No ejecutado, lo ejecuta el autor:** compilación, clippy, pruebas, `docs-check`,
`arch-check`, `deny` y `machete`.

## Riesgos conocidos

- El código no se ha compilado.
- La caché de GIF no tiene límite de tamaño.
- Un comando propio llamado `gif` respondería además de esta función.

## Firma

Firmado: Claude-B · 2026-12-12 · base a75f78a · parches 0001 a 0006 · parcial: falta compilar, el overlay y los ajustes en la interfaz
