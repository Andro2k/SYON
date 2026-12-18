# ADR-0056: `zip` e `image` para empaquetar los reportes

- Estado: Aceptada
- Fecha: 2026-12-18

## Contexto

El [diseño 019](../designs/019-registro-y-reportes.md) pide que un reporte lleve el registro de la ejecución actual y
hasta tres capturas reducidas, y que se pueda guardar como `.zip` cuando no hay conexión. Eso necesita escribir un
archivo `.zip` y decodificar y volver a codificar imágenes. La biblioteca estándar no hace ninguna de las dos cosas.

## Decisión

Se añaden `zip` e `image` como dependencias directas de `syon-engine`, que es quien arma el reporte:

- `zip` 9 sin funciones por defecto y solo con `deflate-flate2`: escribir un `.zip` con compresión Deflate. Las
  funciones por defecto (cifrado, `bzip2`, `zstd`, `lzma`...) no se usan.
- `image` 0.25 sin funciones por defecto y solo con `jpeg` y `png`: leer una captura PNG o JPEG, reducirla a 1280
  píxeles de lado y guardarla como JPEG de calidad 80.

Ninguna entra en `syon-app` (solo depende de `syon-domain`, regla 2 de `arch-check`): allí vive solo el modelo y el
puerto `ReportSink`. Las dos ya estaban en `Cargo.lock` (`zip` por `sherpa-onnx-sys`, `image` por GPUI), así que no
suman crates nuevos al árbol ni licencias nuevas; solo `syon-engine` pasa a pedirlas.

## Alternativas consideradas

- Escribir el `.zip` a mano con `flate2`: se evita una dependencia directa, pero obliga a mantener el formato (cabeceras,
  directorio central, CRC) para un archivo que otras personas abrirán con su programa.
- Enviar las capturas sin reducir: sin `image`, pero una captura de 4K supera sola el límite de 4 MB del reporte.
- Reducir con `ffmpeg` como en las miniaturas de las recompensas: exige tener `ffmpeg` en el `PATH`, y aquí la reducción
  no es opcional.

## Consecuencias

- Compilar `syon-engine` activa `image` con los códecs `jpeg` y `png` en la misma compilación que GPUI; las funciones se
  suman, no chocan.
- Si cambia la API de `zip` (cambia de versión mayor con frecuencia), solo se toca `report_pack.rs`.
- Las capturas salen siempre como JPEG: pierden la transparencia, que en una captura de pantalla no importa.
