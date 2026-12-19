# syon-report-http

Adaptador del envío de reportes de SYON (F9, [diseño 019](../../docs/designs/019-registro-y-reportes.md),
[ADR-0057](../../docs/adr/0057-envio-de-reportes-por-netlify-con-clave-incrustada.md)). Implementa el puerto `ReportSink`
de `syon-app`: hace un `POST` JSON a la función de Netlify de SYON, que reenvía el reporte a un webhook de Discord que
solo ella conoce. Envía **una sola vez**: no reintenta, y qué hacer con un fallo lo decide la pantalla de Reportes.

## Contrato con la función

`POST https://syonbot.netlify.app/api/report`, cabecera `x-syon-key` y cuerpo JSON:

```json
{
  "kind": "error | sugerencia | otro",
  "description": "…",
  "contact": null,
  "version": "0.10.1",
  "system": "windows x86_64",
  "log": null,
  "images": [{ "name": "captura-1.jpg", "data": "<JPEG en base64>" }]
}
```

Responde `204` si el reporte llegó a Discord. La función valida tamaños y tipos y limita las peticiones por IP.

## Qué no hace

- No guarda la clave: la recibe por constructor y su `Debug` la oculta. Quién la incrusta es el binario (ADR-0018).
- No nombra la dirección del servidor en sus errores.
