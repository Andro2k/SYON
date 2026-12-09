# ADR-0042: Imágenes de emotes descargadas a disco por un adaptador

- Estado: Propuesta (la acepta el autor)
- Fecha: 2026-12-09

## Contexto

La interfaz tiene que dibujar los emotes del chat (P82, P85). GPUI solo carga imágenes remotas si la aplicación le da un
cliente HTTP, y aun así las guarda solo en memoria: se volverían a bajar en cada arranque. Meter red en `syon-ui` además
rompería la idea del [ADR-0003](0003-arquitectura-hexagonal-workspace.md): la interfaz no habla con el mundo, lo hace el engine por sus
adaptadores. El [ADR-0020](0020-carpeta-personal-punto-syon.md) ya reserva `~/.SYON/cache` para datos regenerables.

## Decisión

- `syon-app` define el puerto `ImageStore` (`fetch(&EmoteImage) -> ruta del archivo`), el tipo `EmoteImage` y el error
  `ImageError`. `EmoteImage` solo se construye con un identificador válido (`emote_image_url`) y lleva la dirección del CDN
  fijo de su plataforma, así que ningún adaptador recibe una dirección que escriba un espectador.
- Un adaptador nuevo, `syon-assets-http`, lo implementa con `reqwest`. Baja la imagen de `static-cdn.jtvnw.net` o de
  `files.kick.com`, comprueba por sus primeros bytes que es PNG, GIF, WebP o JPEG (no se fía de `Content-Type`), limita el
  tamaño a 2 MiB (también cuando el servidor no anuncia la longitud), no sigue redirecciones y la guarda en
  `<caché>/images/<plataforma>/<id>.<extensión>` con un archivo temporal que renombra, así que nunca queda un archivo a
  medias. Con el archivo ya guardado no vuelve a pedir nada.
- `syon-engine` tiene el servicio (`images.rs`) y la función `Engine::fetch_emote_image(emote, done)`, que ejecuta la
  descarga en su runtime y llama a `done` al terminar, igual que `list_platform_rewards`.
- `syon-ui` guarda en el modelo (`EmoteImagesModel`) qué imágenes se han pedido y cuáles están listas, y el puente
  (`fetch_emote_images`) las pide al engine y devuelve un `UiMessage::EmoteImage` por cada una. La vista dibuja desde el
  archivo local; mientras no está, muestra el nombre del emote.
- `xtask/src/arch_check.rs` reconoce el prefijo `syon-assets-` como adaptador.

## Alternativas

- Dar a GPUI un cliente HTTP (`gpui-pre-reqwest-client`): menos código, pero red dentro de la interfaz, sin caché en
  disco y con una dependencia más cuya compatibilidad con `gpui-pre` no se comprobó.
- Descargar dentro de `syon-platform-kick` y `syon-platform-twitch`: un adaptador no depende de otro y los emotes de terceros
  (7TV, BTTV, FFZ) no son de ninguna plataforma; un crate propio los acoge sin tocar los de plataforma.

## Consecuencias

- Sin dependencias externas nuevas: reutiliza `reqwest` y `tokio` (con `fs`); `deps.md` anota las funciones que suma.
- Esta versión no caduca ni limpia la caché por tamaño, y un emote que falla no se reintenta en la sesión. Hasta que
  haya limpieza, la carpeta solo crece con los emotes que se vean en el chat.
- No hay deduplicación entre descargas simultáneas del mismo emote dentro del almacén: la evita el modelo de la interfaz,
  que no pide dos veces el mismo emote. Si dos llegaran a coincidir, la última sirve el archivo de la primera.
- Los emotes de terceros y las insignias reutilizarán el puerto: añadir otro origen es una variante de `EmoteImage` y su
  CDN en la lista permitida.
