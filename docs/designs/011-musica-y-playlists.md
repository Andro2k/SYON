# Diseño 011: música y playlists (F7)

- Estado: Aceptado por el autor el 2026-12-03 (propuesto el 2026-12-02 y revisado el 2026-12-03)
- Fase: F7
- Fecha: 2026-12-02; revisión del 2026-12-03
- Origen: fase F7 del [roadmap](../roadmap.md). El autor eligió seguir con F7 el 2026-12-02, porque el TTS lo va a
  cambiar. La primera versión usaba yt-dlp como proceso externo y una caché de audio en disco. El 2026-12-03 el autor
  prefirió el enfoque de Sonora (un cliente propio de YouTube y reproducción en streaming, sin yt-dlp ni archivos de
  audio en disco) por los términos de YouTube; esta revisión lo recoge. El autor aceptó el diseño el 2026-12-03; la
  decisión queda registrada en el [ADR-0029](../adr/0029-cliente-propio-de-youtube-para-la-musica.md) y las
  decisiones de la sección 14 se leen con lo que dice su primer párrafo.
  Revisión del 2026-12-06: el contraste en vivo del parche 6 falló (YouTube pide sesión y PO token en todos los
  perfiles) y el autor decidió D10, «algo como lo que tiene Sonora» ([ADR-0037](../adr/0037-motor-de-javascript-para-el-reproductor-incrustado.md)).

## 1. Objetivo y alcance

Paridad con las filas «Música» y «PO token para YouTube» de la [paridad](../requirements/paridad.md): los
espectadores piden canciones por el chat, SYON las busca, las pone en una cola y las reproduce en el equipo del
streamer, y el overlay de música que dejó F6 muestra lo que suena.

**Dentro:**

- Los comandos de chat de música: pedir (`sr`), saltar, qué suena, pausar, reanudar, ver la cola propia y el
  volumen.
- La cola con sus límites (tamaño, canciones por usuario, enfriamiento y duración máxima), el historial y las
  playlists guardadas.
- Un cliente propio de YouTube, como invitado: búsqueda, datos de la pista y el audio, sin procesos externos.
- La reproducción local con pausa, reanudación, volumen y posición, con el audio solo en memoria.
- La publicación de lo que suena en el overlay de música: el contrato `OverlayEvent::Music` ya existe
  ([diseño 009](009-servidor-de-overlays.md), D8).
- Ajustes `[music]` y un subcomando `syon music` para probar y gestionar playlists sin interfaz.

**Fuera:**

- La vista previa del vídeo, los paneles de cola, historial y ajustes, las teclas multimedia globales y la
  elección del dispositivo de audio desde una pantalla: son interfaz y llegan con F9. F7 deja la lógica y los
  puertos que esas pantallas usarán.
- Iniciar sesión con una cuenta de Google o de YouTube Premium, y cualquier cosa que guarde, convierta o exporte
  el audio. SYON solo reproduce lo que YouTube sirve a un invitado.
- Otros servicios de música (Spotify, SoundCloud, etc.), la normalización de sonoridad y que SYON acepte
  cualquier cosa que no sea una búsqueda o un vídeo de YouTube (sección 10).

## 2. Qué hace MiniKick

Leído en su código (`e4d7502`, el mismo que usó el diseño 009), para saber qué se pide de paridad y qué no
conviene copiar. No se copia código.

| Pieza | Dónde | Qué hace |
|-------|-------|----------|
| Comandos | `backend/handlers/music_handler.py` | Siete: pedir, saltar, qué suena, pausar, reanudar, ver la cola propia o una posición, y volumen de 0 a 100. Cada uno se activa por un prefijo configurable. Sin consulta, `sr` responde cómo se usa |
| Límites | mismo archivo y ajustes `youtube_*` | Tamaño de la cola, canciones por usuario (cuenta también la que suena), enfriamiento por usuario y duración máxima en minutos (10 por defecto en `add_to_queue`). Los ajustes se llaman `youtube_max_queue_size`, `youtube_max_user_songs`, `youtube_user_cooldown` y `youtube_max_song_duration`; hay un interruptor `music_service_enabled` |
| Consulta | `backend/utils/youtube_url_utils.py` | Clasifica el texto en búsqueda, vídeo de YouTube (lo normaliza a `watch?v=<id>`, también `youtu.be`, `shorts`, `embed` y `live`) u otro enlace. Reconoce una lista fija de hosts de YouTube |
| Resolución y descarga | `backend/workers/music_worker.py` | yt-dlp con `ytsearch1:` para búsquedas, `noplaylist` para un vídeo suelto, una lista de clientes de reproducción y la comprobación de la duración máxima. Baja el audio a un archivo `yt_<id>.<ext>` de una caché con tope de 5000 MB, y guarda las búsquedas en `youtube_search_cache` |
| Reproducción | `providers/music/youtube_music_provider.py` | `QMediaPlayer` de Qt: pausa, reanudación, volumen, posición, cambio de dispositivo, «ducking» (bajar la música mientras habla la voz) y normalización de sonoridad opcional |
| Persistencia | `backend/database/database_manager.py` y `music_storage.py` | Tablas `music_queue`, `music_playlists`, `music_playlist_items` y `youtube_search_cache`, y un historial que se carga por proveedor |
| PO token | `backend/services/music/po_token_*` y `providers/music/youtube_po_token_provider.py` | Un complemento de yt-dlp pide el token por un identificador; un generador lo produce con una página de un motor de navegador, que queda «caliente» 20 s por si llega otra petición, y el token se conserva hasta 6 horas |

**Lo que no conviene copiar.** Tres cosas, y las tres salen de la elección del autor del 2026-12-03: el audio en
archivos de una caché de 5000 MB, yt-dlp como programa que baja esos archivos, y un PO token que depende de un
motor de navegador que SYON no tiene. El enlace que no es de YouTube se le pasa tal cual a yt-dlp
(`add_to_queue` lo usa como consulta), que sabe abrir centenares de sitios: en SYON eso sería dejar que un
espectador haga que el equipo del streamer pida una dirección arbitraria (sección 10).

## 3. Qué hace Sonora

Leído en [`sonorahq/sonora`](https://github.com/sonorahq/sonora) (`186a4dc`) y en su cliente
[`sonorahq/ytmusic-rs`](https://github.com/sonorahq/ytmusic-rs) (`22ee5d4`). **Los dos son GPL-3.0-or-later: se
toman las ideas, no el código.** SYON las escribe desde cero a partir del comportamiento descrito aquí (sección
10).

| Idea | Qué hace Sonora |
|------|-----------------|
| Cliente propio | No usa yt-dlp: un crate suyo habla con la API interna de YouTube y elige entre varios «clientes» de reproducción |
| Orden de clientes | Prueba primero los que YouTube sirve sin PO token (uno de invitado, con URLs directas, y el reproductor incrustado). El cliente con sesión, que sí necesita token, va el último |
| URLs cifradas | El reproductor incrustado devuelve URLs cifradas: baja el script del reproductor de YouTube y lo ejecuta en un motor de JavaScript incluido en la aplicación para resolver la firma y un parámetro de ralentización. Si un script no se puede leer, lo recuerda y no insiste hasta que YouTube cambie de reproductor |
| Streaming | No guarda un archivo: lee el audio por rangos de HTTP de 1 MiB, con varias peticiones a la vez, porque el servidor de medios entrega un rango acotado a toda velocidad pero va a goteo con una petición larga. Si un rango se atasca lo pide otra vez desde el byte donde se paró, y si la URL caduca pide otra |
| Formato | El audio llega como AAC en DASH fMP4. Lo decodifica con Symphonia (códecs AAC e isomp4) y suena con `rodio` y `cpal`. El decodificador lo abre sin posibilidad de buscar; para saltar a un punto empalma la cabecera con el segmento que indica el índice del archivo |
| Calidad | Elige el mejor AAC que se sirva: hasta 256 kbps con Premium, 128 kbps sin él y 48 kbps como último nivel |
| PO token | Un navegador oculto (una ventana de webview con la página incrustada de YouTube, de unos 270 MiB) lo genera. Se queda abierto 20 s tras la última respuesta y el token se reutiliza 6 horas. Mientras no hay uno real, manda un token de «arranque en frío» que YouTube acepta solo para el primer megabyte o dos |
| Qué no hará | Su README dice que no implementará descargas, exportación de streams protegidos ni nada que se salte una suscripción: si el servicio pide suscripción, Sonora también |

Del resto de Sonora (el empalme sin silencio entre pistas y el ajuste de sonoridad) no se toma nada en F7.

## 4. Punto de partida en SYON

- **Contrato de overlay.** `NowPlaying` (título, artista, miniatura, duración y posición) y
  `OverlayEvent::Music(Option<NowPlaying>)` ya están en `syon-app`, y la página `music` del servidor ya los
  dibuja ([diseño 009](009-servidor-de-overlays.md), sección 6). Falta quien los alimente. El contrato no dice si
  la pista está en pausa (sección 9).
- **Reproducción.** `AudioPlayer::play` reproduce un clip hasta el final y no ofrece pausa, volumen ni posición;
  `rodio` está fijado en `=0.23.0` con solo las funciones `playback` y `hound`, es decir, solo WAV
  ([ADR-0022](../adr/0022-reproduccion-de-audio-con-rodio.md)).
- **HTTP.** `reqwest` 0.12 con `rustls-tls` y `json` ya está en el workspace; `tokio` entra con la función `sync` y
  el engine arranca su propio runtime. Un cliente de YouTube no pide una dependencia de red nueva.
- **Almacenes.** `syon-storage-sqlite` ya tiene `rusqlite` con `bundled` y dos bases (`rewards.sqlite3` y
  `widgets.sqlite3`, [ADR-0023](../adr/0023-almacen-sqlite-para-recompensas.md) y
  [ADR-0024](../adr/0024-biblioteca-sqlite-para-recompensas.md)).
- **Comandos.** `ChatCommand` solo sabe responder con un texto. Los comandos de música tienen efectos, así que
  no caben ahí; el prefijo sí es el mismo (`[chat] prefix`).
- **Patrón de servicio.** La voz ya enseñó el camino: un consumidor del bus con su propio canal acotado
  (`tts_chat`), un trabajador del engine y un puerto por cada pieza que toca el mundo real
  ([diseño 006](006-tts.md)).
- **Política de dependencias.** El punto 5 de [ADR-0004](../adr/0004-politica-de-dependencias.md) manda ejecutar
  como proceso externo lo que dependa de Python o de un navegador, y cita yt-dlp y el PO token. Con el enfoque de
  Sonora ya no hay ni yt-dlp ni navegador, así que ese punto deja de aplicar a YouTube y hace falta un ADR que lo
  diga y que registre el cliente propio (parche 1 del plan).

## 5. Arquitectura

```mermaid
flowchart LR
    chat["Chat unificado (bus)"]:::eng --> svc["MusicService (engine)"]:::eng
    cli["syon music"]:::bin --> svc
    svc --> cola["MusicQueue y reglas (syon-app)"]:::app
    svc -->|"TrackSource"| yt["syon-music-youtube"]:::adp
    svc -->|"MusicPlayer"| rodio["syon-music-rodio"]:::adp
    svc -->|"MusicStore"| sqlite["syon-storage-sqlite"]:::adp
    svc -->|"OverlayPublisher"| overlay["syon-overlay-http (F6)"]:::adp
    svc -->|"ChatSender"| plat["Kick y Twitch"]:::adp
    yt -->|"HTTPS"| web["YouTube y su servidor de medios"]:::ext

    classDef dom fill:#e9d8fd,stroke:#6b46c1,color:#1a202c
    classDef app fill:#bee3f8,stroke:#2b6cb0,color:#1a202c
    classDef adp fill:#c6f6d5,stroke:#2f855a,color:#1a202c
    classDef eng fill:#feebc8,stroke:#c05621,color:#1a202c
    classDef bin fill:#e2e8f0,stroke:#4a5568,color:#1a202c
    classDef ext fill:#fed7d7,stroke:#c53030,color:#1a202c
```

**`syon-app` (sin I/O):**

- `MusicQuery` y `classify_music_query`: texto del espectador a búsqueda o vídeo de YouTube, con la lista fija de
  hosts y sin dependencias (sección 10).
- `Track`: identificador de YouTube, título, artista, duración y miniatura; solo datos, que son lo que guardan las
  playlists, el historial y las búsquedas. Quién la pidió (plataforma, identificador del autor y nombre) va aparte,
  en `Requester`, y la pista en la cola es una `QueueEntry` con las dos cosas; sin `Requester` es una pista del
  streamer.
- `MusicQueue`: la cola, el enfriamiento por usuario, la cuenta de canciones por usuario (incluida la que suena),
  los límites y el historial en memoria. Es lógica pura, con el reloj inyectado, y se prueba entera sin red ni
  disco.
- Puertos, cada uno con su fallo tipado y sin `thiserror` como el resto:
  - `TrackSource`: `search(consulta)` y `lookup(id)` devuelven un `Track` con su duración, sin tocar el audio, y
    `open(track)` devuelve el audio de la pista **entero, en memoria** (`bytes`, formato y duración). Son tres
    métodos porque ocurren en momentos distintos: los dos primeros al pedirse, para poder contestar con el título,
    y `open` al tocar, o antes, al precargar la siguiente.
  - `MusicPlayer`: recibir esos bytes y reproducirlos, pausar, reanudar, volumen, posición y aviso de fin de pista.
    No se amplía `AudioPlayer`: el de la voz es un «suena y vuelve», y mezclarlos rompería la cohesión de ambos.
  - `MusicStore`: historial, playlists, búsquedas guardadas (solo datos de la pista) y el volumen y la cola entre
    arranques.

**Adaptadores nuevos** (un crate por cada pieza con una librería distinta, como en F4 y F5; `arch-check` ya
reconoce el prefijo `syon-music-`):

- `syon-music-youtube`: el cliente de invitado. Pide los datos al servidor, elige el mejor formato de audio,
  lo lee por rangos con reintentos y renovación de la URL, y se niega a hablar con otro host que no sea de YouTube
  (sección 10).
- `syon-music-rodio`: implementa `MusicPlayer` (D2 decide con qué códecs y cómo).
- `MusicStore` lo implementa `syon-storage-sqlite`, con una base nueva `music.sqlite3`.

**Engine.** `MusicService` es un trabajador con su propio canal de órdenes que reúne lo anterior: recibe las
órdenes del chat y del binario, mueve la cola, abre la siguiente pista mientras suena la actual, publica el
overlay y responde por el chat. Arranca si `[music] enabled` es verdadero, igual que la voz.

**Cómo consigue el audio `syon-music-youtube`** (en orden y con un fallo claro si ninguno sirve):

1. El cliente de invitado, que devuelve URLs directas sin PO token.
2. Si el primero falla: el reproductor incrustado, que devuelve URLs cifradas y exige un motor de JavaScript
   (`rquickjs`, D10 y [ADR-0037](../adr/0037-motor-de-javascript-para-el-reproductor-incrustado.md)) que
   ejecute, del script del reproductor, solo la función de la firma y la del parámetro `n`.
3. Nunca: el cliente con sesión ni el navegador oculto para el PO token (D5).

Los nombres y versiones de esos clientes cambian cada pocas semanas y **no** se fijan en este diseño: van como
constantes del adaptador, con un solo sitio donde actualizarlas.

## 6. Comandos de chat

Siete, con el prefijo de `[chat] prefix` y un nombre configurable en `[music]` (D6):

| Comando | Qué hace | Quién (propuesta) |
|---------|----------|-------------------|
| `sr <consulta>` | Resuelve, comprueba límites y duración, encola y responde con el título y la posición. Sin consulta, explica cómo se usa | Todos |
| `skip` | Salta la pista actual | Moderador |
| `song` | Dice qué suena, o que está en pausa o que no hay nada | Todos |
| `pause` y `resume` | Pausa y reanuda | Moderador |
| `playlist [n]` | Sin número, las posiciones de la cola que pidió quien escribe (en tandas de 8 por mensaje, como MiniKick); con número, esa posición | Todos |
| `volume [0-100]` | Sin número, el volumen actual; con número, lo cambia | Moderador |

El consumidor del bus aplica **las mismas reglas que la automatización del chat** (usuarios ignorados, frases
requeridas y bloqueadas, duplicados y el enfriamiento de [diseño 005](005-comandos-filtros-antispam.md)), con la
misma función compartida que ya usó la voz, para que un comando de música no se salte el antispam. Un chat de Kick
sin identidad propia queda excluido igual que en los demás comandos. Las respuestas salen por `ChatSender` a la
plataforma de origen, con el texto de un espectador pasado siempre por `plain` y sin variables sustituibles.

## 7. Cola, límites e historial

- **Límites** (`[music]`, nombres de MiniKick sin el prefijo `youtube_`): `max_queue_size`, `max_user_songs`,
  `user_cooldown_seconds` y `max_song_duration_minutes`. Valores propuestos: 50, 3, 30 y 10; el último es el de
  MiniKick y los demás son una propuesta, no los de MiniKick, que no se leyeron.
- **Orden de comprobación**, igual que MiniKick: servicio activo, consulta no vacía, cola no llena, enfriamiento,
  límite por usuario y duración. Cada fallo tiene su mensaje. MiniKick anota el enfriamiento justo antes de
  resolver, así que una consulta que luego no se resuelve igualmente lo gasta; SYON lo devuelve si la consulta
  falla, como hace P3 con el hueco entre envíos.
- **Historial:** cada pista que termina o se salta se guarda con quién la pidió y cuándo. Solo son datos de la
  pista (identificador, título, artista y duración), nunca audio. Sirve para volver a encolar sin buscar de nuevo y
  para las pantallas de F9.
- **Persistencia de la cola** entre arranques (D7): MiniKick la guarda en `music_queue`. Guarda identificadores; el
  audio se vuelve a pedir al tocar.
- **Una sola pista suena a la vez** y la siguiente se abre cuando la actual lleva un tiempo sonando, así que en
  memoria hay como mucho dos pistas. Si abrir una falla, la pista se salta, se avisa en el chat y se registra; la
  cola sigue.

## 8. Playlists

Una playlist es una lista con nombre de pistas ya resueltas, solo con sus datos (`music_playlists` y
`music_playlist_items`, como en MiniKick). Sin interfaz, se gestionan con
`syon music playlist list|create|add|remove|play`: `play` las encola por delante o detrás de la cola actual,
respetando solo el límite de tamaño de la cola, no el de por usuario. Reproducir una playlist del streamer no
pasa por el chat.

## 9. Overlay de música

El engine publica `OverlayEvent::Music(Some(NowPlaying))` al empezar una pista, al pausar, al reanudar y al
cambiar de posición con un salto, y `Music(None)` cuando la cola queda vacía. La página avanza la barra con su
reloj, así que no hace falta publicar cada segundo.

Hay dos huecos en el contrato de F6 que F7 necesita:

- **Pausa.** `NowPlaying` no dice si la pista suena. Con la barra avanzando sola, una pista en pausa seguiría
  moviéndose en el overlay. Propuesta: un campo `paused: bool` en `NowPlaying` y su soporte en la página.
- **Quién la pidió.** MiniKick lo muestra; es opcional. Propuesta: `requester: Option<String>`.

Los dos cambios tocan `crates/syon-app/src/overlay.rs` y la página `music`, que hoy están en el frente de P37
(Claude-B, en curso, [estado](../estado.md)). **No se tocan hasta que P37 termine o su responsable lo coordine**
(regla 9 de [AGENTS.md](../../AGENTS.md)); el parche que lo hace va después del cierre de P37.

La miniatura es una dirección remota de YouTube. Hay que comprobar contra la política de contenido del servidor
([ADR-0026](../adr/0026-servidor-de-overlays.md)) que OBS pueda cargarla; si no, se baja a memoria y se sirve como
un medio por identificador, que es como el servidor entrega todo lo demás.

## 10. Seguridad, licencia y términos de YouTube

**El texto de un espectador.** Ahora no hay programa externo, pero sigue llegando a una red. Reglas, todas con
prueba:

- **Solo YouTube.** Se acepta una búsqueda, o un enlace cuyo host esté en la lista fija (`youtube.com`,
  `www.`, `m.`, `music.`, `youtube-nocookie.com` y `youtu.be`). Cualquier otro enlace se rechaza con un mensaje.
- **Un vídeo, nunca una lista.** Un enlace de vídeo se reduce a un identificador de 11 caracteres validado, como
  MiniKick; lo que sobra de la dirección se descarta. El cliente nunca recibe una URL del espectador, solo ese
  identificador o el texto de la búsqueda.
- **Solo hosts de YouTube, también en las respuestas.** El cliente HTTP rechaza cualquier host que no sea de
  YouTube o de su servidor de medios, y lo mismo en cada redirección. Las URLs de audio vienen de la respuesta de
  YouTube, así que esa lista es lo que impide que una respuesta rara mande al equipo a otra parte.
- **Plazos y tamaños.** Un plazo para cada petición y para cada rango, un tope de bytes por pista
  (`max_track_mb`) y la duración comprobada antes de abrir. Una pista que no cabe se rechaza sin leerla entera.
- **Nada en disco.** El audio vive en memoria y se suelta al terminar o saltar la pista. No hay carpeta de caché
  de audio ni archivos temporales de audio; hay una prueba que lo comprueba.
- **Registro.** Todo lo que llegue de YouTube pasa por el redactor del engine antes de registrarse
  (`"música: …"`), como `TtsError::Failed`.

**Licencia.** Sonora y `ytmusic-rs` son GPL-3.0-or-later. SYON se escribe desde el comportamiento descrito en la
sección 3, sin copiar su código ni sus scripts ni traducirlos línea a línea, y sin tenerlo abierto al lado mientras
se escribe. Quien redactó este diseño sí leyó esos repositorios; si el autor quiere una separación más estricta (que
quien escriba el cliente no los haya leído), debe decidirlo antes del parche 5. El repositorio de SYON no declara
hoy ninguna licencia.

**Términos de YouTube.** Esto reduce el riesgo; no lo quita, y no soy abogado.

- Lo que evita el enfoque: guardar copias del audio, lanzar un programa que baja archivos, iniciar sesión o
  saltarse una suscripción, y empaquetar ni exportar nada. SYON solo reproduce lo que YouTube sirve a un
  invitado, que es la línea que Sonora dice no cruzar.
- Lo que no evita: el cliente usa la API interna y no documentada de YouTube, que es lo que hacen Sonora y yt-dlp, y
  YouTube puede cambiarla o bloquearla cuando quiera. Que sea streaming no hace que los términos de YouTube
  lo autoricen; eso lo decide el autor con sus propias lecturas de las condiciones.
- Hay una alternativa que no toca esa API: el reproductor oficial incrustado de YouTube dentro de una página del
  servidor de overlays, que suena desde OBS como fuente de navegador (D1, opción C). No se evalúa aquí sus
  condiciones de uso.

## 11. Ajustes y binario

```toml
[music]
enabled = false
volume = 50
max_queue_size = 50
max_user_songs = 3
user_cooldown_seconds = 30
max_song_duration_minutes = 10
max_track_mb = 48
persist_queue = true

[music.commands]
sr = "sr"
skip = "skip"
song = "song"
pause = "pause"
resume = "resume"
playlist = "playlist"
volume = "volume"
```

Todo con un valor por defecto, `enabled = false` y la regla de [ADR-0028](../adr/0028-un-valor-invalido-descarta-solo-su-seccion.md):
un valor inválido descarta solo la sección `[music]` y no apaga Kick. `syon run` arranca la música si está
habilitada y dice por la consola qué suena. `syon music play <consulta>` busca, abre y reproduce una pista
y sale con un código distinto de cero si algo falla, como `syon tts`.

## 12. Plan de parches (tras la aceptación)

Un parche es atómico y deja el repositorio en verde por sí solo.

1. Aceptación: estado de este diseño, índice y el ADR que sustituye el punto 5 de ADR-0004 para YouTube
   (cliente propio, sin yt-dlp ni navegador) y registra la función de `rodio` y los códecs que D2 elija.
2. `syon-app`: `MusicQuery`, `Track`, `MusicQueue` y los ajustes `[music]` con sus pruebas.
3. `syon-storage-toml`: la sección `[music]`.
4. `syon-storage-sqlite`: `music.sqlite3` con historial, playlists, búsquedas y cola, solo datos.
5. `syon-music-youtube`: cliente de invitado, búsqueda, elección de formato, lectura por rangos en memoria, lista
   de hosts y límites, con un servidor HTTP falso local en las pruebas, como `syon-tts-kokoro` tuvo su programa
   falso.
6. **Contraste en vivo con el autor** (este entorno no llega a YouTube): que el cliente de invitado sirva audio
   hoy y que el AAC en fMP4 se decodifique con los códecs elegidos. De él salen D2 y D10.
7. `syon-music-rodio`, con su ADR si cambia las funciones de `rodio`.
8. `MusicService` en el engine: cola, reproducción, comandos del chat y respuestas.
9. `syon music` en el binario y el arranque desde `run`.
10. Overlay: la publicación de `Music` y, tras P37, los campos `paused` y `requester` (sección 9).
11. Ducking con la voz, si D4 lo incluye.
12. El reproductor incrustado y el motor de JavaScript para sus URLs cifradas (D10), con su ADR. El contraste del
    parche 6 lo pidió (2026-12-06); hecho en [ADR-0037](../adr/0037-motor-de-javascript-para-el-reproductor-incrustado.md),
    sin poder probarlo con YouTube real: el nuevo contraste del autor es P66.
13. Cierre: paridad, `docs/deps.md`, estado, walkthrough y el contraste en vivo.

## 13. Criterio de salida

- `sr` con una búsqueda y con un enlace de YouTube busca, encola y reproduce; un enlace de otro sitio se rechaza.
- La cola respeta cada límite, con su mensaje, y `playlist`, `song`, `skip`, `pause`, `resume` y `volume` hacen lo
  que dice la sección 6, con los permisos de D6.
- El historial, las playlists y (si D7 lo pide) la cola sobreviven a un reinicio.
- Ningún archivo de audio queda en disco, ni durante ni después de reproducir.
- El overlay de música muestra la pista, la pausa y el final de la cola.
- Los fallos de red y de YouTube no detienen la cola ni a las plataformas, y si YouTube deja de servir audio, el
  chat recibe un error claro.
- Las comprobaciones de [AGENTS.md](../../AGENTS.md) y `cargo deny` en verde, y el contraste en vivo del autor con
  YouTube real (queda anotado en `docs/estado.md`, no cambia el estado del diseño).

## 14. Decisiones del autor

Cada decisión lleva una recomendación. Al aceptar el diseño el 2026-12-03, el autor toma D1 a D9 con la
recomendación de cada una (D1 ya era suya); D10 queda abierta a propósito hasta el contraste en vivo del parche 6.
Si alguna recomendación no era lo que quería, hay que decirlo antes de que empiece el parche que la usa.

**D1. De dónde sale el audio.** Opciones: (A) un cliente propio de invitado, con streaming en memoria, como
hace Sonora; (B) yt-dlp como proceso externo y una caché de audio en disco, que era la primera versión de este
diseño; (C) el reproductor oficial incrustado de YouTube en una página del servidor de overlays, que suena en OBS.
**El autor se inclinó por A el 2026-12-03** por los términos de YouTube, y el diseño está escrito para ella.
Recomendación: A. C es la única que no toca la API interna de YouTube, pero ata el sonido a OBS abierto, a los
anuncios y a que el vídeo permita incrustarlo, y no la he evaluado a fondo.

**D2. Decodificación y reproducción.** Hoy `rodio` solo lee WAV. Opciones: (A) leer la pista entera a memoria y
decodificarla ya completa, con los códecs AAC e isomp4 de `symphonia` activados en `rodio` y sin otro programa;
(B) streaming progresivo, que empieza a sonar antes, como Sonora, con un decodificador que no busca y
probablemente una bifurcación de `rodio` (pide ADR y mantenimiento). **Recomendación: A.** La pista cabe en
memoria (a 128 kbps, unos 10 MB en 10 minutos), el tiempo hasta la primera nota es de segundos y la pista siguiente
se abre mientras suena la actual. Hay que confirmar con una pista real, en el contraste en vivo, que la versión de
`symphonia` de `rodio` 0.23 abre ese AAC en fMP4; Sonora lo abre sin posibilidad de buscar y empalma
cabeceras para saltar, y aquí no hace falta buscar. No se pudo verificar en este entorno. **2026-12-06:** el contraste en vivo no llegó al audio (YouTube pidió sesión
antes), así que D2 sigue como A y sin comprobar con una pista real; pasar a la opción B (streaming progresivo,
como Sonora) no tiene evidencia que lo pida y sería otro ADR.

**D3. Un puerto nuevo para la música** (`MusicPlayer`) en vez de ampliar `AudioPlayer`. **Recomendación: nuevo.**

**D4. Ducking y sonoridad.** MiniKick baja la música mientras suena la voz y puede normalizar la sonoridad.
Opciones: ducking en F7 (el engine avisa al reproductor cuando la voz suena), solo ducking, o ninguno hasta F9.
**Recomendación: ducking en F7, que es barato; sonoridad fuera** (pide analizar el audio). Como el TTS va a
cambiar, el ducking se engancha al hecho de que suene la voz y no a un motor concreto.

**D5. PO token.** Sonora lo genera con un navegador oculto que SYON no tiene. Opciones: (A) no tenerlo: se usan
los clientes que YouTube sirve sin token y, si ninguno sirve, el chat recibe un error claro; (B) un navegador del
sistema en modo sin ventana, como proceso externo (contradice la elección de D1 y añade una dependencia de
sistema); (C) esperar a F9, si el motor de la interfaz trae un webview. **Recomendación: A.** Es la pieza más
frágil de F7: YouTube la cambia sin avisar, y lo que sirva hoy sin token puede dejar de servir mañana. Eso se sabe
en el contraste en vivo del parche 6. **2026-12-06:** el contraste falló con todos los perfiles de invitado
(YouTube pide sesión, es decir, un PO token). D5 sigue en A: el reproductor incrustado de D10 es el siguiente
intento sin token; si tampoco sirve, la opción C (un webview de F9) se reabre con P66. **2026-12-11:** el autor elige la opción B de P66 (un cliente como el de Sonora) y se empieza por el tramo sin token, con clientes nuevos, `visitorData` y cabeceras del servidor de audio ([WT-0.7.0_13](../walkthroughs/WT-0.7.0_13.md)); el solver de JavaScript, la sesión y el PO token son P97.

**D6. Comandos y permisos.** Nombres configurables en `[music.commands]` con los de la sección 6 por defecto.
Los de control (`skip`, `pause`, `resume` y `volume`) exigen moderador por defecto. MiniKick no lo comprobaba en el
manejador que leí. **Recomendación: moderador, ajustable.**

**D7. Persistir la cola entre arranques**, como MiniKick. **Recomendación: sí, con `persist_queue` para
apagarlo.**

**D8. Defaults de límites** de la sección 11 (50, 3, 30 s, 10 min y 48 MB por pista). **Recomendación:
aceptarlos.**

**D9. Alcance de enlaces:** solo YouTube y búsquedas (sección 10). **Recomendación: sí.** Ampliarlo a otros
servicios es otro diseño.

**D10. Motor de JavaScript.** Si el cliente de invitado no basta y hace falta el reproductor incrustado (sección
5), habrá que ejecutar JavaScript dentro de SYON para resolver URLs cifradas. Opciones: `rquickjs` (QuickJS, con
código en C que se compila, como `rusqlite` con `bundled`) o `boa_engine` (todo en Rust, más lento y más largo de
compilar). **Decidido por el autor el 2026-12-06: `rquickjs`, como lo hace Sonora** (el cliente de invitado no
bastó: YouTube pidió sesión). Qué ejecuta, con qué límites y qué queda fuera, en el
[ADR-0037](../adr/0037-motor-de-javascript-para-el-reproductor-incrustado.md).

## 15. Riesgos y pendientes

- **YouTube cambia y el cliente se rompe.** Lo hará. Sonora lo lleva con un repositorio propio que actualiza a
  menudo; SYON asume ese mantenimiento al dejar yt-dlp, que reparte una comunidad grande. Los nombres y las
  versiones de los clientes van en un solo sitio, y el chat recibe un error claro cuando falla.
- **Términos de YouTube.** La sección 10 dice lo que el enfoque evita y lo que no. Es del mismo tipo que la
  verificación que ya está pendiente antes de F10 para los secretos de aplicación ([estado](../estado.md),
  «Pendiente de decidir o verificar»); se añadió ahí al aceptar este diseño.
- **Coordinación con P37.** La sección 9 toca archivos del frente de overlays. Hasta que cierre, F7 no los
  edita.
- **Sin contraste real en este entorno.** Todo lo que toca YouTube y el audio real se verifica con el autor; las
  pruebas usan un servidor HTTP falso y un reproductor de pruebas, como la voz.
- **Memoria.** Dos pistas de hasta 48 MB cada una es poco, pero se cuenta: un directo o una pista sin duración se
  rechaza, y `max_track_mb` lo acota.
- **Licencia.** Escribir el cliente sin copiar el de Sonora exige disciplina (sección 10). Copiar código GPL
  obligaría a que SYON también fuese GPL, y eso no se decide aquí.
