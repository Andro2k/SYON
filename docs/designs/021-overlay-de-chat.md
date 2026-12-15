# Diseño 021: Overlay de chat

- Estado: Implementado
- Fecha: 2026-12-14
- Fase: F6

## Objetivo

Subir la calidad visual del chat en OBS sin frameworks ni paso de compilación (ADR-0026).

## Decisiones

- Tarjetas con avatar a la izquierda, color y etiqueta por rol, marca de plataforma y hora.
- La página se separa en `chat.html`, `chat.css` y `chat.js`, unidos al armar la tabla de páginas.
- `?demo=1` muestra mensajes de ejemplo sin conectarse.
- Sin `color-mix()`: versiones anteriores de OBS no lo admiten.
- Roles, plataforma, comandos, hora, tiempo en pantalla y dirección del flujo se configuran en la
  aplicación, que los envía al overlay en vivo.
- El avatar lo resuelve la aplicación (ya tiene caché); la página muestra la inicial si no llega.

## Plan de parches

1. Diseño nuevo de la página.
2. Ajustes nuevos en `settings.toml` y envío al overlay.
3. Controles en la interfaz.
4. Avatares.

Después: borrados y baneos (WT-0.9.0_83), y avisos de suscripción. Los baneos se emparejan por nombre,
que es lo único que trae el evento.
