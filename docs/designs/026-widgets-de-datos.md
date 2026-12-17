# Diseño 026: Widgets de datos

- Estado: Implementado
- Fecha: 2026-12-15
- Fase: F6

## Objetivo

Segundo grupo de widgets del [diseño 024](024-widgets-de-tiempo.md): encuesta, marcador, muertes y top chatters.

## Decisiones

- Encuesta y top chatters son tarjetas formales de color sólido, como el reloj: el acento de fondo y texto oscuro,
  o negra con `?style=dark`. En la encuesta la cuenta atrás va en una etiqueta y la opción ganadora queda resaltada;
  en los chatters el primero se ve más grande, y cada fila lleva el puesto, la inicial, el nombre y el conteo.
- Marcador y muertes son pixel art: caja con borde y esquinas escalonadas, iconos de rejilla (trofeo, calavera) y
  cifras dibujadas con cuadrados SVG. Así no hace falta una fuente de píxeles, que obligaría a empaquetarla y a
  ampliar la política de seguridad.
- Los estilos comunes van en `base.css` y las funciones de píxeles en `common.js`.
- Los avatares de los chatters no están en este diseño: la tabla muestra la inicial. Las fotos irán aparte, como
  en el chat.

## Plan

1. Estos cuatro widgets.
2. Mensaje fijado, shoutout y los dos de emotes.
