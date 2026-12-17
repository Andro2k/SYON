# Diseño 027: Widgets de mensajes y emotes

- Estado: Implementado
- Fecha: 2026-12-16
- Fase: F6

## Objetivo

Último grupo de widgets del [diseño 026](026-widgets-de-datos.md): mensaje fijado, shoutout, combo de emotes y explosión
de emotes.

## Decisiones

- El mensaje fijado es la tarjeta formal de color sólido de la encuesta (`?style=dark` la pone negra), con una chincheta
  junto a la etiqueta y el texto en grande.
- El shoutout es un cartel de tercio inferior: una barra blanca oblicua con el nombre del canal, un bloque de color con
  el avatar y una barra oscura con el enlace. Entra desplegándose y sale recogiéndose al revés (texto, barra oscura,
  barra blanca y bloque). Sigue durando `?duration=` segundos.
- El combo de emotes usa la píldora negra del temporizador: el emote y el contador `x12` en el color de acento, con un
  rebote por cada suma y un desvanecido al terminar.
- La explosión de emotes mantiene sus límites (100 partículas, solo imágenes del CDN) y gana variedad: tamaños,
  retardos y giros distintos, y un fundido de entrada y de salida.
- Sin cambios en los datos que envía la aplicación.

## Plan

1. Los cuatro widgets, en un parche.
