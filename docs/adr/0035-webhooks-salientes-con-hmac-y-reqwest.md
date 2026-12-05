# ADR-0035: webhooks salientes con firma `hmac` y entrega propia sobre `reqwest`

- Estado: Aceptada por el autor el 2026-12-05, junto con el [diseño 014](../designs/014-webhooks-salientes.md)
- Fecha: 2026-12-05

## Contexto

F8 añade webhooks salientes ([diseño 014](../designs/014-webhooks-salientes.md)): SYON avisa por HTTP a Discord, Home
Assistant, Node-RED o un servicio propio. Los destinos genéricos reciben una firma HMAC-SHA256 que les permite comprobar
que la carga viene de SYON y descartar repeticiones antiguas, y la entrega tiene que reintentar sin frenar al resto de
la aplicación. El árbol ya tiene `reqwest`, `serde_json`, `sha2` y `rand`. No tiene una implementación de HMAC.

[ADR-0004](0004-politica-de-dependencias.md) pide un ADR para cada dependencia directa nueva, y
[ADR-0012](0012-almacen-de-credenciales.md) fijó cómo se guardan los secretos en disco.

## Decisión

1. La firma se calcula con **`hmac` 0.12** sobre el `sha2` 0.10 que ya usa SYON, en el adaptador nuevo
   `syon-webhook-reqwest`. La carga firmada es `"<timestamp>." + cuerpo`, el resultado va en hexadecimal en
   `X-SYON-Signature-256` y la marca de tiempo, en milisegundos, en `X-SYON-Timestamp`. Los destinos de Discord no
   llevan firma.
2. El cliente HTTP es el `reqwest` 0.12 del árbol, sin seguir redirecciones, con 3 s para conectar y 5 s en total.
3. La política de entrega vive en `syon-engine` (cola de 1000 con carriles crítico y efímero, cuatro intentos, retroceso
   aleatorio de hasta 30 s, `Retry-After` con el mismo tope y una entrega en vuelo por destino) y el adaptador solo sabe
   formatear, firmar y enviar. El puerto `WebhookSender` de `syon-app` las separa.
4. Las direcciones y los secretos de los destinos se guardan en `webhooks.toml`, junto a `credentials.toml`, con el mismo
   escritor atómico y permisos `0600` en Unix. Quedan en claro en disco, igual que los tokens OAuth.
5. Las constantes de entrega son las de MiniKick y no son ajustes; se revisan tras el contraste en vivo.

## Alternativas consideradas

- **Firmar con `sha2` a mano**, sin `hmac`: una dependencia menos, pero una primitiva criptográfica escrita por el
  proyecto, con riesgo de error en el relleno de la clave y sin la comparación en tiempo constante que `hmac` ofrece
  para quien la use. `hmac` solo trae `digest`, que `sha2` ya usa.
- **`ring` o `aws-lc-rs`**: más grandes, compilan código en C y ya hay una pila de TLS en el árbol; no compensan para una
  sola firma.
- **No firmar**: un receptor no podría distinguir una carga de SYON de una falsa, y Home Assistant o Node-RED expuestos
  a internet serían un riesgo.
- **Un cliente HTTP distinto** (`ureq`, `hyper` directo): sumaría una pila de red más sin ventaja.
- **Cifrar `webhooks.toml`**: sin un servicio de secretos del sistema la clave tendría que vivir junto al archivo y el
  cifrado sería solo aparente. Se retoma cuando exista ese almacén.

## Consecuencias

- Una dependencia directa nueva, `hmac`, anotada en `docs/deps.md` en el parche que la añade, y `cargo deny` y
  `cargo machete` la vigilan como al resto.
- `hmac` 0.12 convive en el árbol con `hmac` 0.13, que ya traen `zip` y `pbkdf2` y usa `digest` 0.11. Usar 0.13 obligaría a
  subir también `sha2` a 0.11 (hoy 0.10, ADR-0014), así que se queda en 0.12; `cargo deny` avisa de la duplicada
  (`multiple-versions = "warn"`) hasta que `sha2` suba.
- La firma y el formato de Discord quedan confinados en un solo crate; el engine no sabe qué es Discord.
- Quien migre un receptor de MiniKick tiene que cambiar el nombre de las tres cabeceras.
- Un reinicio pierde lo que esté pendiente: no hay cola en disco. Se abre un diseño si el uso real lo pide.
- Los secretos en claro con `0600` en Unix y, en Windows, la carpeta de datos restringida a mano (P21).
