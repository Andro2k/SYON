# WT-0.9.0_65 — Ajustes de la disposición del Chat

## Contexto

El autor marcó sobre una captura el hueco superior, el destino de envío al pie y la alineación del
primer mensaje de cada grupo con su avatar. Base: `cd9bc29`.

## Cambios

- `views/chat.rs`: «Enviar a» pasa a la franja superior; el avatar queda a la altura de la primera
  burbuja, con la cabecera encima.
- `views/chat_panel.rs`: las pestañas comparten alto con la franja y caben en una fila (panel de 320 px).
- `shell.rs`: el Chat ya no lleva el margen superior del contenedor.

## Verificación

Solo `cargo fmt --all --check`. Sin compilar ni probar: a cargo del autor.
