# Diseño 019: pantallas de Registro y Reportes

- Estado: Aceptado (por el autor, 2026-12-14)
- Fase: F9

## Objetivo

Ver `syon.log` dentro de la aplicación y, después, enviar reportes con el registro y capturas sin
publicar el webhook de Discord en un binario de código abierto.

## Registro

- `syon-engine::log_reader` lee `syon.log.1` y `syon.log`, separa por ejecuciones (marca de arranque) y
  filtra. Es lógica pura junto a quien escribe el formato, con pruebas.
- La vista lee en segundo plano, solo mientras está abierta, y relee cuando cambia el archivo.
- Lista virtual de una línea por entrada; la entrada elegida se ve completa debajo.
- Filtros: ejecución, nivel, origen (crate) y texto. Acciones: copiar y abrir la carpeta.

## Reportes

- Puerto `ReportSink` en `syon-app`; el envío HTTP, en un adaptador propio.
- El destino es una función de Netlify que guarda la URL del webhook y reenvía a Discord. Limita el
  tamaño (unos 4 MB en total) y la frecuencia.
- Se adjunta solo la ejecución actual comprimida, hasta 3 imágenes reducidas y la versión y el sistema.
- Antes de enviar se muestra lo que se enviará: el registro oculta secretos, pero puede tener datos del chat.
- Sin conexión o con error, se puede guardar un `.zip`.
- El botón «Reportar» de una línea del registro llega con esta pantalla.

## Plan de parches

1. Lectura y filtrado del registro.
2. Pantalla de Registro.
3. Modelo del reporte, puerto y `.zip` (dependencias nuevas con su ADR).
4. Función de Netlify.
5. Adaptador de envío y pantalla de Reportes.
