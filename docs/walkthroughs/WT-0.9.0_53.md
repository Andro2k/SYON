# WT-0.9.0_53: emotes animados en el chat y diseño de `!gif`

## Contexto

Los emotes GIF se veían estáticos en el chat de la interfaz. La descarga y la caché eran correctas: GPUI solo avanza
los fotogramas de un `img()` que tiene identificador, porque guarda en el estado de ese elemento por cuál va, y los
emotes se pintaban sin él.

## Cambios

- `crates/syon-ui/src/views/chat.rs`: cada emote lleva un identificador `emote-<fila>-<posición>`.
- `docs/designs/018-gifs-de-giphy-en-el-chat.md`: diseño propuesto de `!gif`; sin código.

## Verificación

`cargo fmt --all --check` en verde. **No ejecutado, lo ejecuta el autor:** compilación, clippy, pruebas,
`docs-check`, `arch-check`, `deny` y `machete`.

## Riesgos conocidos

GPUI detiene la animación cuando la ventana no está activa y cuando el sistema pide reducir el movimiento.

## Firma

Firmado: Claude-B · 2026-12-12 · base e9883ad · parches 0001 y 0002 · parcial: falta compilar el arreglo y aceptar el diseño 018
