# Diseño 024: Widgets de tiempo

- Estado: Implementado
- Fecha: 2026-12-15
- Fase: F6

## Objetivo

Dar a temporizador, cronómetro y reloj el mismo cuidado visual que el chat ([diseño 021](021-overlay-de-chat.md))
y la música ([diseño 023](023-overlay-de-musica.md)).

## Decisiones

- Temporizador y cronómetro son una píldora negra con un anillo de progreso que empieza en el centro superior
  y avanza en el sentido del reloj. El temporizador lo vacía con la duración total; el cronómetro da una vuelta
  por minuto.
- Al terminar, el temporizador llena el anillo, parpadea tres segundos y se esconde hasta la siguiente cuenta.
- El reloj es una tarjeta de color sólido (el acento) con AM y PM apilados a la izquierda en el formato de 12
  horas; `?style=dark` la pone negra.
- Los estilos comunes van en `base.css`, para que el resto de widgets los reutilicen después.
- `?label=` sigue disponible y se muestra sobre la píldora; `?demo=1` muestra una cuenta de ejemplo.

## Plan

1. Temporizador, cronómetro y reloj.
2. Los otros ocho widgets, por grupos.
