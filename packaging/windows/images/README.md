# Imágenes del instalador

PNG en esta carpeta, con estos nombres exactos. Todas son opcionales.

| Archivo | Tamaño (px) | Dónde se ve |
|---|---|---|
| `lateral.png` | 430 × 824 | Columna izquierda de la bienvenida y del final |
| `icono.png` | 159 × 159 | Esquina superior derecha de las demás páginas |
| `fondo-claro.png` | 1272 × 922 | Fondo de las páginas con Windows en modo claro |
| `fondo-oscuro.png` | 1272 × 922 | Fondo de las páginas con Windows en modo oscuro |

El instalador sigue el modo claro u oscuro de Windows. `lateral.png` e `icono.png` se usan en los dos (el guion los
asigna también a las variantes `DynamicDark`; sin ellas, el modo oscuro muestra las imágenes de Inno Setup), así que
conviene que traigan su propio fondo. Los fondos van detrás del texto: deben ser muy suaves.
