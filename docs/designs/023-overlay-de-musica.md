# Diseño 023: Overlay de música

- Estado: Implementado
- Fecha: 2026-12-15
- Fase: F6

## Objetivo

Que lo que suena se vea bien en OBS, con el mismo criterio que el chat ([diseño 021](021-overlay-de-chat.md)).

## Decisiones

- Cuatro tamaños: ancho (por defecto), cuadrado con la información debajo de la portada, compacto y barra.
- El fondo es la portada ampliada y desenfocada con un velo oscuro. No se leen sus píxeles porque las
  portadas vienen de otros servidores y el navegador lo impide.
- La página se separa en `music.html`, `music.css` y `music.js`, unidos al armar la tabla de páginas.
- `?layout=` elige el tamaño, `?pos=` la esquina (por defecto arriba a la izquierda) y `?demo=1` muestra una canción de ejemplo.
- Los estilos comunes siguen en `base.css`.

## Plan de parches

1. Página nueva con los cuatro tamaños.
2. Elegir el tamaño desde la aplicación, en vivo, como en el chat.

Fuera de alcance: emotes que reaccionan, que requieren eventos nuevos.
