# WT-0.9.0_102: mensaje fijado, shoutout y emotes

## Contexto

Último grupo de widgets, según el [diseño 027](../designs/027-widgets-de-mensajes.md), pedido por el autor con un vídeo de
referencia para el shoutout. Con él, los 11 widgets de la aplicación tienen el diseño nuevo.

## Cambios por capa

- Adaptador (`syon-overlay-http`): mensaje fijado con la tarjeta formal (`?style=dark` la pone negra); shoutout como cartel de
  tercio inferior que se despliega al entrar y se recoge al revés al salir, con el avatar del canal o su inicial; combo de
  emotes en la píldora con rebote y desvanecido; explosión de emotes con tamaños, retardos y giros variados.
- Documentos: diseño 027, estados de los diseños 023, 024, 026 y 027 (`Implementado`) y estado. Se mueven a
  `docs/frentes-hechos.md` las filas que pasaron de 10.

## Parches

0001 reserva, 0002 diseño, 0003 widgets, 0004 este walkthrough.

## Archivos afectados

`crates/syon-overlay-http/src/pages.rs`, `pages/widgets/{pinned,shoutout,emote-combo,emote-explosion}.html`, `docs/`.

## Verificación

- `rustfmt --check` sobre `pages.rs`: correcto.
- `cargo clippy -p syon-overlay-http`, `cargo test -p syon-overlay-http`, `docs-check`, `arch-check` y `cargo xtask verify`: no ejecutado: lo ejecuta el autor.
- OBS: sin ver.

## Riesgos conocidos

- La salida del shoutout dura unos 0,9 s más que el tiempo configurado en `?duration=`.
- El mensaje fijado se oculta de golpe al retirarlo, sin animación de salida.

## Firma

Firmado: Claude-D · 2026-12-16 · base 5f8dd70 · parches 0001 a 0004 · parcial: sin compilar ni probar; lo ejecuta el autor
