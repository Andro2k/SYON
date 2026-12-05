# syon-webhook-reqwest

Adaptador de los webhooks salientes de SYON (F8, [diseño 014](../../docs/designs/014-webhooks-salientes.md),
[ADR-0035](../../docs/adr/0035-webhooks-salientes-con-hmac-y-reqwest.md)). Implementa el puerto `WebhookSender` de
`syon-app`: da formato a la carga de un evento, la firma y hace el `POST` a un destino, **una sola vez**. No reintenta,
no espera ni decide qué hacer con un fallo: eso es política del engine. Es el único lugar que sabe qué es Discord.

## Cómo se conecta

```mermaid
flowchart LR
    port["WebhookSender<br/>syon-app"]:::app
    subgraph crate["syon-webhook-reqwest"]
        sender["ReqwestWebhookSender"]:::adp
        payload["payload<br/>sobre genérico e inserción de Discord"]:::adp
        signature["signature<br/>HMAC-SHA256"]:::adp
    end
    dest["Destino del streamer<br/>Discord, Home Assistant, Node-RED…"]:::ext
    port --> sender
    sender --> payload
    sender --> signature
    sender -->|"POST JSON"| dest
    classDef app fill:#bee3f8,stroke:#2b6cb0,color:#1a202c
    classDef adp fill:#c6f6d5,stroke:#2f855a,color:#1a202c
    classDef ext fill:#fed7d7,stroke:#c53030,color:#1a202c
```

## Qué hace

- **Valida el destino** con `WebhookEndpoint::validate` antes de abrir ninguna conexión: una dirección de Discord por
  `http`, un destino sin eventos o uno de Discord con secreto vuelven como fallo permanente, sin tocar la red.
- **Carga genérica:** `{schema_version: 1, id, type, platform, timestamp, data}` en JSON.
- **Carga de Discord:** una inserción con título y color por tipo, campos (cada valor recortado a 1024 caracteres), la
  descripción (hasta 2000 caracteres) y `allowed_mentions: {parse: []}`, para que un mensaje del chat con `@everyone` no
  mencione a nadie. Sin firma.
- **Cabeceras:** `Content-Type: application/json`, `User-Agent: SYON-Webhooks/1`, `X-SYON-Event-Id` y
  `X-SYON-Timestamp`. Con secreto, en los destinos genéricos, `X-SYON-Signature-256`: HMAC-SHA256 de
  `"<timestamp>." + cuerpo`, en hexadecimal.
- **La marca de tiempo es la del evento** (`received_at`, la misma que lleva el cuerpo), no la del envío, de modo que
  un reintento lleva la misma firma que el primer intento. Un receptor que quiera descartar repeticiones puede
  deduplicar por `X-SYON-Event-Id`; uno que rechace marcas viejas debe dejar un margen mayor que lo que tarda la cola
  en reintentar (unos minutos).
- **Transporte:** `POST` con `reqwest` y `rustls`, 3 s para conectar y 5 s en total, **sin seguir redirecciones** (un
  3xx se devuelve tal cual y no se reintenta).
- **Respuesta:** el estado HTTP y, si el destino manda `Retry-After` en segundos, esa espera (la forma de fecha HTTP se
  ignora). El cuerpo de la respuesta no se lee.

## Qué nunca sale de aquí

Ni la dirección, ni el secreto, ni el cuerpo aparecen en lo que devuelve: un fallo de red se describe con un texto fijo
(`plazo agotado`, `no se pudo conectar`…) porque el mensaje de `reqwest` trae la dirección completa, y la de un webhook de
Discord lleva su token en la ruta. Las pruebas lo comprueban con un servidor local.

## Pruebas

Un servidor HTTP local en un puerto efímero (sin red) comprueba las cabeceras, la firma contra un cálculo
independiente y contra el vector 2 de la RFC 4231, un 2xx, un 429 con `Retry-After`, un 5xx, un 4xx, un 302 sin
seguir, un destino caído, un plazo agotado y los destinos inválidos. **Un canal real de Discord y un receptor propio no
se han contrastado todavía:** lo hace el autor al cerrar F8.
