# ADR-0057: enviar los reportes a una función de Netlify con una clave incrustada

- Estado: Aceptada
- Fecha: 2026-12-19

## Contexto

El [diseño 019](../designs/019-registro-y-reportes.md) pide que una persona pueda mandar un reporte (descripción,
registro de la ejecución y hasta tres capturas) sin salir de SYON, y que el autor lo reciba en Discord. SYON es público
y GPL ([ADR-0033](0033-licencia-gpl-3-0-or-later.md)): la URL de un webhook de Discord metida en el binario la
extraería cualquiera, que podría publicar en el canal del autor o borrar el webhook. El registro puede llevar texto del
chat, así que tampoco sirve un issue público de GitHub para los adjuntos.

## Decisión

- SYON hace un `POST` JSON a una función de Netlify (`https://syonbot.netlify.app/api/report`). El webhook de Discord
  vive solo en las variables de entorno de esa función, y se puede rotar sin publicar una versión nueva de SYON.
- La función exige una clave en la cabecera `x-syon-key`. Va incrustada en el binario con `option_env!`
  (`SYON_REPORT_KEY`), igual que las credenciales de las plataformas
  ([ADR-0018](0018-credenciales-de-aplicacion-incrustadas.md)): nunca en git, y solo el binario `syon` toca el entorno.
  Sin clave no hay destino y la pantalla solo ofrece guardar el `.zip`.
- La clave **no es un secreto fuerte**: quien desensamble el binario la obtiene. Solo filtra el ruido casual. La
  protección real está en el servidor: límite de tamaño, validación de tipos y de capturas (deben ser JPEG), límite de 5
  reportes por minuto y por IP, y menciones de Discord desactivadas.
- El adaptador es el crate `syon-report-http`, que implementa `ReportSink`; el engine lo ensambla con
  `Engine::start_reports`, como hace con `start_gifs`.

## Alternativas consideradas

- Webhook de Discord directo desde la app: se filtra en el binario. Descartado.
- Un issue de GitHub: público; el registro puede llevar datos del chat. Descartado para adjuntos.
- Sentry o similar: pensado para volcados de fallos, más pesado de lo que hace falta.
- Un `.zip` que la persona arrastra a mano al servidor de Discord: se mantiene como alternativa («Guardar .zip»), sin
  depender de la red ni de ninguna clave.

## Consecuencias

- Rotar la clave exige publicar una versión nueva de SYON y cambiar la variable en Netlify; mientras tanto, los
  binarios viejos reciben `401`. Rotar el webhook de Discord no exige nada de SYON.
- La clave es un secreto de la CI (`SYON_REPORT_KEY` en los secretos del repositorio), como las demás.
- Si Netlify cambia sus límites (hoy, 6 MB por petición), hay que revisar `MAX_REPORT_BYTES`: con el máximo de 4 MB, las
  capturas crecen un tercio al pasar a base64 y el peor caso queda en unos 5,3 MB.
