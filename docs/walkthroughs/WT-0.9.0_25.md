# WT-0.9.0_25: el chat dibuja los emotes

## Contexto

Tercera parte de los emotes del chat (P87, a petición del autor). WT-0.9.0_20 dejó la partición del mensaje y la URL de cada emote en `syon-app`, y WT-0.9.0_23 el
almacén de imágenes en disco, con su modelo y su puente en la interfaz ([ADR-0042](../adr/0042-imagenes-de-emotes-en-disco.md)). Esta parte los usa en
`views/chat.rs`. Las insignias no entran en el encargo.

## Cambios por capa

Solo `crates/syon-ui/src/views/chat.rs` (y una frase del README de `syon-ui`):

- **Dibujo.** Un mensaje con emotes se parte con `split_message` y se dibuja como una fila que salta de línea (`h_flex().flex_wrap()`): el texto por palabras y cada emote como
  `img()` de 24 px de alto y ancho según su proporción. Un mensaje sin emotes se dibuja como antes, de una pieza, con su ajuste de línea normal.
- **Mientras no hay imagen** (llega, falló o el archivo no se puede leer) se ve el nombre del emote atenuado con la misma altura de 24 px, así que la fila no cambia de alto
  cuando llega la imagen. GPUI anima los GIF y los WebP animados por su cuenta.
- **Petición.** `request_images` pide al engine las imágenes de las filas nuevas (al crear la vista, al llegar mensajes y al cambiar el filtro) con
  `EmoteImagesModel::request` y `EngineBridge::fetch_emote_images`: cada emote se pide una sola vez. Si no se puede ni lanzar el hilo del puente, el emote queda fallido y se ve su
  nombre. Actualizar el modelo ahí no avisa a las vistas; cuando llega la imagen, `UiMessage::EmoteImage` avisa y la fila se vuelve a dibujar.
- **Funciones puras** (`emote_images`, `body_segments`) para probar sin GPUI.
- No toca `models.rs`, `bridge.rs`, el engine ni los textos: no hay cadenas nuevas.

## Verificación

- Las funciones puras y sus 3 pruebas se compilaron y ejecutaron aparte, en un crate de prueba con el mismo código sobre `syon-app` y `syon-domain` (3 pruebas en verde).
- Antes de este parche, `syon-app` y `syon-assets-http` ya estaban probados (WT-0.9.0_20 y WT-0.9.0_23).
- **`syon-ui` no se compiló** (a petición del autor, que lo compila). El código usa `img`, `ObjectFit`, `StyledImage::with_fallback` y `flex_wrap` de GPUI, con las firmas leídas de
  `gpui-pre 0.3.15`.
- No ejecutado: `cargo deny`, `machete`, `clippy` ni las pruebas de `syon-ui`.

## Qué mirar al compilar y ejecutar

- Si algún método no existe con ese nombre en GPUI Kit (`flex_wrap`, `gap_x_1`, `with_fallback`), es un ajuste de una línea.
- La fila con emotes salta de línea dentro de la burbuja, que limita su ancho al 80 %: comprobar que envuelve bien con mensajes largos y que el texto por palabras se ve natural (los espacios
  entre palabras salen de un hueco fijo, no del espacio del texto).
- Que la lista no se desajuste al llegar las imágenes (el alto está reservado, pero un emote ancho puede cambiar el salto de línea) y cuánta CPU gastan varios emotes animados a la vez.
- Que el WebP animado se anima (hasta ahora no se ha visto en la ventana).
- Los emotes de un mensaje que se borra heredan el tachado y el color atenuado del texto, pero no la imagen: no se atenúa.
