# ADR-0026: Servidor de overlays con Axum, un WebSocket por tema, token y medios por identificador

- Estado: Aceptada por el autor el 2026-11-30, al aprobar el [diseño 009](../designs/009-servidor-de-overlays.md)
- Fecha: 2026-12-01

## Contexto

F6 necesita un servidor local que OBS abra como fuente de navegador y que muestre en vivo lo que ocurre en el
engine: recompensas, chat, música y once widgets. El [diseño 009](../designs/009-servidor-de-overlays.md) lo
describe entero; este ADR recoge las decisiones duraderas que no deben cambiar sin otro ADR. MiniKick ofrece el
mismo servicio en `127.0.0.1:8090` y SYON mantiene ese puerto por defecto, pero no copia varias de sus defensas
(sección 2 del diseño): cabeceras CORS abiertas, la ruta del disco en la URL de los medios y ninguna
comprobación de `Host`.

El número 0025 lo ocupa el [ADR-0025](0025-sherpa-onnx-integrado.md) del TTS integrado, que se aceptó mientras
el diseño 009 estaba pendiente; por eso los ADR de F6 son el 0026 y el 0027.

## Decisión

El servidor es un adaptador nuevo, `syon-overlay-http`, que implementa el puerto `OverlayPublisher` de
`syon-app`. No conoce al engine ni a otros adaptadores, y recibe un `Handle` de `tokio` y un puerto.

- **Dónde escucha:** solo `127.0.0.1`. Un puerto ocupado se avisa al arrancar y el engine sigue sin overlays;
  no detiene las plataformas.
- **Un WebSocket por tema** (`rewards`, `chat`, `music` y `widgets`) en `GET /ws?topic=<tema>`. Las páginas solo
  escuchan: lo que manden se descarta y una trama de más de 4 KiB se rechaza. Al conectar se envía el último
  estado de cada tema que se reenvía, y después los eventos nuevos. Cada conexión tiene una cola de 256
  mensajes; si se llena, se descarta lo más antiguo y se cuenta. Un `ping` cada 15 s descarta las conexiones rotas.
- **Token** de 128 bits aleatorios (32 caracteres hexadecimales) en `?token=`, comparado en tiempo constante.
  Falta o falla → `403`. Se guarda en un archivo propio y nunca se escribe en el registro.
- **Cabecera `Host`** limitada a `127.0.0.1:<puerto>` y `localhost:<puerto>`; otra → `421` (rebinding de DNS).
- **Sin CORS.** Las páginas llevan `Cache-Control: no-store`, `X-Content-Type-Options: nosniff` y una
  `Content-Security-Policy` cerrada.
- **Solo `GET` y `HEAD`;** lo demás → `405`. Cabecera de petición de hasta 8 KiB (`431`) y 5 s para recibirla;
  como máximo 32 conexiones abiertas, y las siguientes reciben `503`.
- **Medios por identificador opaco.** El servidor registra la ruta canónica de cada medio de una recompensa y
  publica `/media/<id>`; un `id` desconocido → `404`. Solo se sirven las extensiones de `MediaKind`, con
  `Range` para vídeo y audio, y se recuerdan como máximo 1024 registros, los más recientes.
- **Páginas incrustadas en el binario** (`include_str!`), sin herramientas de compilación de JavaScript. Los
  textos que escriben los espectadores se insertan con `textContent`, nunca con `innerHTML`.

## Alternativas consideradas

- **Parser HTTP y WebSocket a mano**, como los callbacks de OAuth: más superficie de ataque propia y más código
  que mantener para páginas, medios con `Range` y WebSocket.
- **Un único WebSocket con todos los temas:** una página lenta o con un tema de más bloquearía a las demás, y
  cada página filtraría lo que no le toca.
- **La ruta del disco en la URL del medio** (como MiniKick): obliga a defender cada ruta contra desvíos.
- **Servir las páginas desde una carpeta de recursos:** hay que localizarla al instalar (F10).

## Consecuencias

- Hay un servicio local más en la máquina del streamer, protegido por el token, el `Host` y el límite de
  conexiones, con una prueba por cada defensa.
- Las fuentes de navegador de OBS se vuelven a pegar una vez: el token es nuevo y las rutas antiguas de MiniKick
  (`/overlay`, `/shoutout`…) no se mantienen.
- `cargo xtask arch-check` reconoce el prefijo `syon-overlay-` como adaptador.
- 2026-12-05 (F7): la política de imágenes suma `https://i.ytimg.com` para las miniaturas de las pistas de YouTube. Es la misma clase de excepción que los CDN de emotes de Kick y Twitch: una imagen estática de un host fijo, sin scripts ni conexiones nuevas. Pendiente de comprobar con OBS.
- Pendiente de validar con OBS: las catorce páginas, los medios de las recompensas y los emotes de Kick y Twitch.
