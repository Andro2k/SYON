# Iconos

- `syon.ico` y `syon-1024.png`: el icono de SYON ([ADR-0038](../../docs/adr/0038-icono-del-ejecutable-en-windows.md)). El `.ico`
  sigue siendo el del ejecutable: Windows no acepta SVG para eso.
- `syon.svg` y `syon-mark.svg`: el mismo icono en vectores, trazado a partir del PNG de 1024 px. `syon.svg` es el cuadrado
  oscuro completo y `syon-mark.svg` es la marca sola, para pintarla con el color del texto. Los incrusta
  `crates/syon-ui/src/assets.rs` y la barra superior usa la marca.
- `kick.svg` y `twitch.svg`: los símbolos de las plataformas para la barra de estado, de
  [Simple Icons](https://github.com/simple-icons/simple-icons) (CC0 1.0). Las marcas siguen siendo de sus dueños; se usan
  solo para nombrar la plataforma. Los incrusta `crates/syon-ui/src/assets.rs`.

Los demás iconos de la interfaz son de GPUI Kit (Lucide) y no están en el repositorio; `assets.rs` añade a los 101 que trae
por defecto los que SYON necesita.
