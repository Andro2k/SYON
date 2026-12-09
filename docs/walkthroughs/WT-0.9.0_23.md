# WT-0.9.0_23: imágenes de emotes en disco (puerto, adaptador, engine y puente)

## Contexto

Segunda parte de los emotes del chat (P85, a petición del autor). La primera (WT-0.9.0_20) dejó en `syon-app` la partición del mensaje y la URL
de cada emote. Esta consigue la imagen como archivo local, sin red en la interfaz: [ADR-0042](../adr/0042-imagenes-de-emotes-en-disco.md). Dibujar los emotes
en `views/chat.rs` queda para el parche siguiente.

## Cambios por capa

- **`syon-app`**: puerto `ImageStore` (`fetch(&EmoteImage)` devuelve la ruta del archivo), `EmoteImage` (solo se construye con un identificador válido y
  lleva la URL del CDN fijo de su plataforma), `ImageError` y `MAX_IMAGE_BYTES` (2 MiB).
- **`syon-assets-http` (crate nuevo, adaptador)**: `HttpImageStore` con `reqwest`. Guarda en `<caché>/images/<plataforma>/<id>.<extensión>`; la extensión sale de
  los primeros bytes (PNG, GIF, WebP o JPEG), no de `Content-Type`. Sin redirecciones, tope de tamaño con y sin longitud anunciada, archivo temporal que se
  renombra. Sin dependencias externas nuevas: reutiliza `reqwest` y `tokio` (con `fs`).
- **`syon-engine`**: `images.rs` (`ImageService`) y `Engine::fetch_emote_image(emote, done)`, que ejecuta la descarga en el runtime y llama a `done` al terminar, como
  `list_platform_rewards`. Si no se puede crear el cliente HTTP se avisa y los emotes se quedan sin imagen; no falla el arranque.
- **`syon-ui`**: `EmoteImagesModel` en `UiState` (qué emotes se han pedido y cuáles están listos o fallidos), `UiMessage::EmoteImage` y
  `EngineBridge::fetch_emote_images`, que pide un lote al engine en un hilo y avisa por cada imagen. Todavía nada lo llama.
- **`xtask`**: el prefijo `syon-assets-` cuenta como adaptador, con su prueba.
- **Documentación**: ADR-0042 (propuesto), índice de ADR, `docs/deps.md`, `AGENTS.md` y el README del crate.

## Archivos afectados

`crates/syon-app/src/{image_store.rs, lib.rs}`, `crates/syon-assets-http/` (nuevo), `crates/syon-engine/{Cargo.toml, src/images.rs, src/engine.rs, src/lib.rs}`,
`crates/syon-ui/src/{models.rs, bridge.rs}`, `xtask/src/arch_check.rs`, `Cargo.toml`, `Cargo.lock` (solo el crate nuevo y la dependencia del engine), `AGENTS.md`,
`docs/{deps.md, adr/0042-*.md, adr/README.md, estado.md, pendientes-hechos.md}`.

## Verificación

- Ejecutado: `cargo test -p syon-app` (4 pruebas nuevas del puerto), `cargo test -p syon-assets-http` (16, con un servidor HTTP local, sin salir a internet),
  `cargo test -p xtask` (39), `cargo clippy -D warnings --all-targets` sobre `syon-app` y `syon-assets-http`, `cargo fmt --all`, `cargo metadata --locked`,
  `cargo xtask arch-check` (18 crates) y `cargo xtask docs-check`.
- Probado aparte, en un crate de prueba que incluye el archivo tal cual: `images.rs` del engine (3 pruebas con un almacén de mentira) y
  `EmoteImagesModel` (3 pruebas).
- **No compilado: `syon-engine` ni `syon-ui`.** En el entorno donde se escribió, el script de compilación de `sherpa-onnx-sys` no podía descargar su
  biblioteca. Los cambios en `engine.rs`, `bridge.rs` y `models.rs` (fuera de `EmoteImagesModel`) se revisaron a mano y siguen los patrones de
  `list_platform_rewards` y `list_rewards`; los verifica el autor.
- No ejecutado: `cargo deny`, `machete` ni las pruebas del resto del workspace.

## Riesgos y pendientes

- Los conflictos de fusión con P83 y P84 se resolvieron a mano en `bridge.rs`, `models.rs` y `engine.rs`: conviene que el autor mire esos tres archivos al compilar.
- No hay limpieza de la caché ni caducidad; un emote que falla no se reintenta en la sesión.
- El ADR-0042 está **propuesto**; lo acepta el autor.
