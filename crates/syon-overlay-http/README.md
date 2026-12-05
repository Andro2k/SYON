# syon-overlay-http

Servidor local de overlays de SYON (F6): sirve las páginas que OBS abre como fuente de navegador, los medios de las
recompensas y un WebSocket por tema, solo en `127.0.0.1` y protegido por un token. Implementa el puerto
`OverlayPublisher` de [`syon-app`](../syon-app/README.md) y no conoce al engine ni a otros adaptadores. El diseño
completo está en el [diseño 009](../../docs/designs/009-servidor-de-overlays.md); las decisiones duraderas, en el
[ADR-0026](../../docs/adr/0026-servidor-de-overlays.md) y el [ADR-0027](../../docs/adr/0027-dependencias-del-servidor-de-overlays.md).

## Cómo se conecta

```mermaid
flowchart LR
    engine["syon-engine<br/>consumidores del bus"]:::eng -->|"OverlayEvent"| port["OverlayPublisher<br/>puerto de syon-app"]:::app
    port --> hub["hub: una cola de 256 mensajes<br/>por conexión + último estado"]:::adp
    hub -->|"un WebSocket por tema"| obs["Páginas en OBS"]:::ext
    obs -->|"GET /widgets/… /media/<id>"| router["Router de Axum<br/>sobre el parser HTTP/1 de Hyper"]:::adp

    classDef app fill:#bee3f8,stroke:#2b6cb0,color:#1a202c
    classDef adp fill:#c6f6d5,stroke:#2f855a,color:#1a202c
    classDef eng fill:#feebc8,stroke:#c05621,color:#1a202c
    classDef ext fill:#fed7d7,stroke:#c53030,color:#1a202c
```

Colores: azul, puertos de `syon-app` · verde, adaptador · naranja, engine · rojo, sistemas externos.

## Qué hace

- `OverlayServer::bind(handle, puerto, token)` abre `127.0.0.1:<puerto>` **antes de volver**: un puerto ocupado es un
  `OverlayServerError::Bind` explícito. Con puerto `0` el sistema elige uno (`local_addr()` dice cuál).
- Sirve el `Router` de Axum con el parser HTTP/1 de Hyper para fijar sus límites: cabecera de hasta **8 KiB**
  (`431`), **5 s** para recibirla y **32** conexiones abiertas (las siguientes reciben `503`).
- Cada petición pasa por tres comprobaciones, en este orden: método (solo `GET` y `HEAD`, si no `405`), cabecera
  `Host` (`127.0.0.1:<puerto>` o `localhost:<puerto>`, si no `421`) y `?token=` comparado en tiempo constante (si
  no `403`). Toda respuesta, también las de error, lleva `Cache-Control: no-store`,
  `X-Content-Type-Options: nosniff` y una `Content-Security-Policy` cerrada (las imágenes solo de `'self'`, `data:` y los hosts de emotes y de miniaturas de YouTube). No hay cabeceras CORS.
- `GET /ws?topic=<rewards|chat|music|widgets>` actualiza a WebSocket; un tema desconocido da `400`. Al conectar,
  la página recibe el último estado de cada clave que se reenvía (música, encuesta, mensaje fijado, contadores,
  chatters, temporizador, cronómetro y visibilidad de cada widget) y después los eventos nuevos. Cada conexión
  tiene una cola de **256** mensajes: si se llena, se descarta el más antiguo y se cuenta, sin frenar a nadie. Un
  `ping` cada **15 s** descarta las conexiones rotas. Lo que mande la página se descarta y una trama de más de
  **4 KiB** cierra la conexión.
- `GET /media/<id>` sirve un medio de una recompensa con `Range` (`206`; un intervalo inválido da `416`). Al
  publicar una alerta, el servidor registra la **ruta canónica** del medio y pone `/media/<id>` en el mensaje: la
  ruta del disco nunca viaja a la página. Un `id` desconocido, un archivo que ya no está o una ruta que ahora
  resuelve a otro sitio dan `404`. Solo se sirven las extensiones de `MediaKind` y se recuerdan 1024 registros.
- Sirve las páginas `/rewards`, `/chat`, `/music` y las once de `/widgets/<slug>`, incrustadas en el binario: un HTML por página con su JavaScript
  y su CSS, sin dependencias ni herramientas de compilación (`src/pages/`; el CSS y las utilidades comunes se
  insertan al armar la tabla). Reciben el token en la URL y lo reenvían a su WebSocket y a los medios. Parámetros de
  la URL: `theme=dark|light|minimal` y `size=25..200` (todas); `platforms=kick,twitch` y `commands=show` (chat). El
  texto de los espectadores se escribe siempre con `textContent`, el color solo se aplica si es `#rrggbb` y las
  imágenes de emotes solo se cargan de los CDN fijos de Twitch y de Kick. Las recompensas se reproducen de una en
  una con una cola de 50, vigilantes de arranque (10 s) y de duración (10 min) y 5 s por defecto en las imágenes;
  el chat conserva las últimas 100 líneas; la música avanza su barra con el reloj de la página.
- Las once páginas de widgets (`shoutout`, `emote-combo`, `poll`, `deaths`, `score`, `pinned`, `chatters`, `clock`,
  `timer`, `stopwatch` y `emote-explosion`) escuchan el tema `widgets`, pintan los estados completos que reciben y
  atienden su propia visibilidad: un widget oculto sigue oculto tras recargar, porque el servidor reenvía su último
  estado de visibilidad. El temporizador, el cronómetro y la encuesta calculan el tiempo con el reloj de la página a
  partir de instantes absolutos, y el reloj de pared no recibe datos (`?hours=12` y `?seconds=0`). La encuesta se
  oculta al borrarse y, al terminar, enseña los resultados unos segundos (`?results=`); las menciones, el combo y la
  explosión de emotes (tope de 100 partículas) son pasajeros. Etiquetas opcionales por URL: `label`, `wins` y
  `losses`, siempre como texto.
- Traduce cada `OverlayEvent` a JSON (`type`, y el resto de campos según el caso). Las URL de los emotes se arman con el
  CDN fijo de su plataforma y solo a partir de un identificador de letras, cifras, guion y guion bajo.
- `publish` no espera: devuelve a cuántas pantallas llegó el evento. Cero (OBS cerrado) no es un error; un servidor
  ya cerrado da `OverlayError::Unavailable`.
- Al soltar el `OverlayServer` (o con `shutdown`) se aborta la tarea de aceptación y, con ella, cada conexión: no
  queda ninguna tarea suelta.

## Qué no hace

- No crea ni lee el token: lo recibe ya validado (`OverlayToken`); su archivo lo gestiona `syon-engine`.
- No decide el puerto, si el overlay está encendido ni qué widgets están activos: eso es de los ajustes y del engine.
- No escucha en ninguna otra interfaz que `127.0.0.1` y no usa HTTPS.
- Las URL de los emotes de Kick (`files.kick.com/emotes/<id>/fullsize`) están **por contrastar en vivo**.

## API pública

| Elemento | Para qué sirve |
|----------|----------------|
| `OverlayServer::bind(handle, puerto, token)` | Abre el puerto y empieza a servir en el runtime de `handle` |
| `OverlayServer::publisher()` | `Arc<dyn OverlayPublisher>`: publica a las pantallas sin esperar |
| `OverlayServer::local_addr()` | Dirección en la que escucha (siempre loopback) |
| `OverlayServer::connections()` | Pantallas conectadas ahora mismo |
| `OverlayServer::shutdown()` | Detiene el servidor y cierra sus conexiones |
| `OverlayServerError` | `Bind { port, source }`, con mensaje propio si el puerto está en uso |

Dependencias: `syon-app`, `syon-domain`, `axum`, `hyper`, `hyper-util`, `subtle`, `serde_json`, `futures-util`,
`log` y `tokio` (ver [`docs/deps.md`](../../docs/deps.md)).
