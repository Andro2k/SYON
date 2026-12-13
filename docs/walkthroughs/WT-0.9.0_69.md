# WT-0.9.0_69: enlaces de GIPHY en el chat

## Contexto

`!gif` recortaba el texto a 50 caracteres y lo buscaba como palabras, así que un enlace no funcionaba.

## Cambios por capa

- `syon-app`: `giphy_link_id` reconoce los enlaces de GIPHY.
- `syon-engine`: admite `!gif <enlace>` y el enlace como mensaje entero; no busca enlaces a otros sitios.
- `syon-assets-http`: pide el GIF por identificador y rechaza el que supera la clasificación permitida.

## Verificación

`cargo fmt --all` aplicado. **No ejecutado, lo ejecuta el autor:** compilación, clippy, pruebas, `docs-check`,
`arch-check`, `deny` y `machete`.
