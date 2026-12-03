# Diseño 011: música y playlists (F7)

- Estado: Propuesta
- Fase: F7
- Fecha: 2026-12-02
- Origen: fase F7 del [roadmap](../roadmap.md). El autor eligió seguir con F7 el 2026-12-02, porque el TTS lo va a
  cambiar. Las decisiones D1 a D9 de la sección 13 esperan su respuesta; hasta entonces nada de este documento
  está aprobado.

## 1. Objetivo y alcance

Paridad con las filas «Música» y «PO token para YouTube» de la [paridad](../requirements/paridad.md): los
espectadores piden canciones por el chat, SYON las baja, las pone en una cola y las reproduce en el equipo del
streamer, y el overlay de música que dejó F6 muestra lo que suena.

**Dentro:**

- Los comandos de chat de música: pedir (`sr`), saltar, qué suena, pausar, reanudar, ver la cola propia y el
  volumen.
- La cola con sus límites (tamaño, canciones por usuario, enfriamiento y duración máxima), el historial y las
  playlists guardadas.
- La búsqueda y la descarga del audio con yt-dlp como proceso externo, y la caché local de audio y de búsquedas.
- La reproducción local con pausa, reanudación, volumen y posición.
- La publicación de lo que suena en el overlay de música: el contrato `OverlayEvent::Music` ya existe
  ([diseño 009](009-servidor-de-overlays.md), D8).
- El PO token de YouTube, según lo que decida D5.
- Ajustes `[music]` y un subcomando `syon music` para probar y gestionar playlists sin interfaz.

**Fuera:**

- La vista previa del vídeo, los paneles de cola, historial y ajustes, las teclas multimedia globales y la
  elección del dispositivo de audio desde una pantalla: son interfaz y llegan con F9. F7 deja la lógica y los
  puertos que esas pantallas usarán.
- Otros servicios de música (Spotify, SoundCloud, etc.) y la normalización de sonoridad, salvo que D4 las pida.
- Que SYON baje nada que no sea audio de YouTube (sección 9).

## 2. Qué hace MiniKick

Leído en su código (`e4d7502`, el mismo que usó el diseño 009), para saber qué se pide de paridad y qué no
conviene copiar. No se copia código.

| Pieza | Dónde | Qué hace |
|-------|-------|----------|
| Comandos | `backend/handlers/music_handler.py` | Siete: pedir, saltar, qué suena, pausar, reanudar, ver la cola propia o una posición, y volumen de 0 a 100. Cada uno se activa por un prefijo configurable. Sin consulta, `sr` responde cómo se usa |
| Límites | mismo archivo y ajustes `youtube_*` | Tamaño de la cola, canciones por usuario (cuenta también la que suena), enfriamiento por usuario y duración máxima en minutos (10 por defecto en `add_to_queue`). Los ajustes se llaman `youtube_max_queue_size`, `youtube_max_user_songs`, `youtube_user_cooldown` y `youtube_max_song_duration`; hay un interruptor `music_service_enabled` |
| Consulta | `backend/utils/youtube_url_utils.py` | Clasifica el texto en búsqueda, vídeo de YouTube (lo normaliza a `watch?v=<id>`, también `youtu.be`, `shorts`, `embed` y `live`) u otro enlace. Reconoce una lista fija de hosts de YouTube |
| Resolución | `backend/workers/music_worker.py` | yt-dlp con `ytsearch1:` para búsquedas, `noplaylist` para un vídeo suelto, un respaldo con la URL de YouTube Music, una lista de clientes de reproducción (`ios`, `android`, `web`, `mweb`) y la comprobación de la duración máxima antes de aceptar |
| Descarga y caché | mismo archivo y `MusicCacheManager` | `bestaudio/best` a un archivo `yt_<id>.<ext>` en una carpeta de caché, con un tope de 5000 MB que se limpia tras cada pista; precarga de la siguiente; la búsqueda se guarda en la tabla `youtube_search_cache` |
| Reproducción | `providers/music/youtube_music_provider.py` | `QMediaPlayer` de Qt: pausa, reanudación, volumen, posición, cambio de dispositivo, «ducking» (bajar la música mientras habla la voz) y normalización de sonoridad opcional |
| Persistencia | `backend/database/database_manager.py` y `music_storage.py` | Tablas `music_queue`, `music_playlists`, `music_playlist_items` y `youtube_search_cache`, y un historial que se carga por proveedor |
| PO token | `backend/services/music/po_token_*` y `providers/music/youtube_po_token_provider.py` | Un complemento de yt-dlp pide el token por un identificador; un generador lo produce con una página de un motor de navegador, que queda «caliente» 20 s por si llega otra petición, y el token se conserva hasta 6 horas |

**Lo que no conviene copiar.** El PO token depende de un motor de navegador que SYON no tiene (D5). El enlace que no
es de YouTube se le pasa tal cual a yt-dlp (`add_to_queue` lo usa como consulta), que sabe abrir centenares de
sitios: en SYON eso sería dejar que un espectador haga que el equipo del streamer pida una dirección arbitraria
(sección 9).

## 3. Punto de partida en SYON

- **Contrato de overlay.** `NowPlaying` (título, artista, miniatura, duración y posición) y
  `OverlayEvent::Music(Option<NowPlaying>)` ya están en `syon-app`, y la página `music` del servidor ya los
  dibuja ([diseño 009](009-servidor-de-overlays.md), sección 6). Falta quien los alimente. El contrato no dice si
  la pista está en pausa (sección 8).
- **Reproducción.** `AudioPlayer::play` reproduce un clip hasta el final y no ofrece pausa, volumen ni posición;
  `rodio` está fijado en `=0.23.0` con solo las funciones `playback` y `hound`, es decir, solo WAV
  ([ADR-0022](../adr/0022-reproduccion-de-audio-con-rodio.md)).
- **Almacenes.** `syon-storage-sqlite` ya tiene `rusqlite` con `bundled` y dos bases (`rewards.sqlite3` y
  `widgets.sqlite3`, [ADR-0023](../adr/0023-almacen-sqlite-para-recompensas.md) y
  [ADR-0024](../adr/0024-biblioteca-sqlite-para-recompensas.md)).
- **Comandos.** `ChatCommand` solo sabe responder con un texto. Los comandos de música tienen efectos, así que
  no caben ahí; el prefijo sí es el mismo (`[chat] prefix`).
- **Patrón de servicio.** La voz ya enseñó el camino: un consumidor del bus con su propio canal acotado
  (`tts_chat`), un trabajador del engine y un puerto por cada pieza que toca el mundo real
  ([diseño 006](006-tts.md)).
- **Procesos externos.** [ADR-0004](../adr/0004-politica-de-dependencias.md), punto 5, ya decide que yt-dlp y la
  generación del PO token corren como proceso externo con versión fija y detrás de un trait. No hay que
  decidirlo otra vez.

## 4. Arquitectura

```mermaid
flowchart LR
    chat["Chat unificado (bus)"]:::eng --> svc["MusicService (engine)"]:::eng
    cli["syon music"]:::bin --> svc
    svc --> cola["MusicQueue y reglas (syon-app)"]:::app
    svc -->|"TrackSource"| ytdlp["syon-music-ytdlp"]:::adp
    svc -->|"MusicPlayer"| rodio["syon-music-rodio"]:::adp
    svc -->|"MusicStore"| sqlite["syon-storage-sqlite"]:::adp
    svc -->|"OverlayPublisher"| overlay["syon-overlay-http (F6)"]:::adp
    svc -->|"ChatSender"| plat["Kick y Twitch"]:::adp
    ytdlp --> proc["yt-dlp (proceso externo)"]:::ext
    ytdlp --> disco["Caché de audio en disco"]:::ext

    classDef dom fill:#e9d8fd,stroke:#6b46c1,color:#1a202c
    classDef app fill:#bee3f8,stroke:#2b6cb0,color:#1a202c
    classDef adp fill:#c6f6d5,stroke:#2f855a,color:#1a202c
    classDef eng fill:#feebc8,stroke:#c05621,color:#1a202c
    classDef bin fill:#e2e8f0,stroke:#4a5568,color:#1a202c
    classDef ext fill:#fed7d7,stroke:#c53030,color:#1a202c
```

**`syon-app` (sin I/O):**

- `MusicQuery` y `classify_music_query`: texto del espectador a búsqueda o vídeo de YouTube, con la lista fija de
  hosts y sin dependencias (sección 9).
- `Track`: identificador de YouTube, título, artista, duración, miniatura y quién la pidió (nombre y plataforma).
- `MusicQueue`: la cola, el enfriamiento por usuario, la cuenta de canciones por usuario (incluida la que suena),
  los límites y el historial en memoria. Es lógica pura, con el reloj inyectado, y se prueba entera sin red ni
  disco.
- Puertos, cada uno con su fallo tipado y sin `thiserror` como el resto:
  - `TrackSource`: `resolve(consulta)` devuelve un `Track` con su duración, sin bajar el audio, y `fetch(track)`
    deja el audio en la caché y devuelve la ruta. Son dos métodos porque ocurren en momentos distintos: el primero
    al pedirse, para poder contestar con el título; el segundo al tocar, o antes, al precargar la siguiente.
  - `MusicPlayer`: cargar un archivo y reproducirlo, pausar, reanudar, volumen, posición y aviso de fin de pista.
    No se amplía `AudioPlayer`: el de la voz es un «suena y vuelve», y mezclarlos rompería la cohesión de ambos.
  - `MusicStore`: historial, playlists, búsquedas guardadas y el volumen y la cola entre arranques.

**Adaptadores nuevos** (un crate por cada pieza con una librería o un programa distinto, como en F4 y F5;
`xtask/src/arch_check.rs` necesita saber el papel de cada nombre nuevo, `role_of`):

- `syon-music-ytdlp`: lanza yt-dlp con argumentos fijos, interpreta su JSON, aplica los plazos y limpia la caché.
- `syon-music-rodio`: implementa `MusicPlayer` (D2 decide con qué códecs).
- `MusicStore` lo implementa `syon-storage-sqlite`, con una base nueva `music.sqlite3`.

**Engine.** `MusicService` es un trabajador con su propio canal de órdenes que reúne lo anterior: recibe las
órdenes del chat y del binario, mueve la cola, pide la descarga de la siguiente mientras suena la actual, publica
el overlay y responde por el chat. Arranca si `[music] enabled` es verdadero, igual que la voz.

## 5. Comandos de chat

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

## 6. Cola, límites e historial

- **Límites** (`[music]`, nombres de MiniKick sin el prefijo `youtube_`): `max_queue_size`, `max_user_songs`,
  `user_cooldown_seconds` y `max_song_duration_minutes`. Valores propuestos: 50, 3, 30 y 10; el último es el de
  MiniKick y los demás son una propuesta, no los de MiniKick, que no se leyeron.
- **Orden de comprobación**, igual que MiniKick: servicio activo, consulta no vacía, cola no llena, enfriamiento,
  límite por usuario y duración. Cada fallo tiene su mensaje. MiniKick anota el enfriamiento justo antes de
  resolver, así que una consulta que luego no se resuelve igualmente lo gasta; SYON lo devuelve si la consulta
  falla, como hace P3 con el hueco entre envíos.
- **Historial:** cada pista que termina o se salta se guarda con quién la pidió y cuándo. Sirve para volver a
  encolar sin buscar de nuevo y para las pantallas de F9.
- **Persistencia de la cola** entre arranques (D7): MiniKick la guarda en `music_queue`.
- **Una sola pista suena a la vez** y la siguiente se precarga cuando la actual lleva un tiempo sonando. Si una
  descarga falla, la pista se salta, se avisa en el chat y se registra; la cola sigue.

## 7. Playlists

Una playlist es una lista con nombre de pistas ya resueltas (`music_playlists` y `music_playlist_items`, como en
MiniKick). Sin interfaz, se gestionan con `syon music playlist list|create|add|remove|play`: `play` las encola
por delante o detrás de la cola actual, respetando solo el límite de tamaño de la cola, no el de por usuario.
Reproducir una playlist del streamer no pasa por el chat.

## 8. Overlay de música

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
([ADR-0026](../adr/0026-servidor-de-overlays.md)) que OBS pueda cargarla; si no, se baja a la caché y se sirve como
un medio por identificador, que es como el servidor entrega todo lo demás.

## 9. Seguridad y límites

El texto de un espectador acaba en un programa externo con acceso a la red. Reglas, todas con prueba:

- **Solo YouTube.** Se acepta una búsqueda, o un enlace cuyo host esté en la lista fija (`youtube.com`,
  `www.`, `m.`, `music.`, `youtube-nocookie.com` y `youtu.be`). Cualquier otro enlace se rechaza con un mensaje, y no
  llega a yt-dlp. Así un espectador no hace que el equipo del streamer pida una dirección interna ni un sitio
  que no se quiso.
- **Un vídeo, nunca una lista.** Un enlace de vídeo se normaliza a `watch?v=<id>` con un identificador de 11
  caracteres validado, como MiniKick, y se pasa siempre `--no-playlist`.
- **Sin shell.** yt-dlp se lanza con una lista de argumentos y la consulta va detrás de `--`; nada se interpola en
  una línea de comandos. La búsqueda la construye SYON (`ytsearch1:` más el texto recortado y de una línea).
- **Plazos y tamaños.** Un plazo para resolver y otro para bajar, un tope de tamaño de archivo y la duración
  comprobada antes de bajar. Un proceso que no termina se mata y se cuenta.
- **Caché acotada.** Tope de megabytes (`cache_max_mb`) y limpieza de lo menos reciente. Los nombres de archivo
  salen del identificador validado, nunca del título.
- **Registro.** Todo lo que sale de yt-dlp pasa por el redactor del engine antes de registrarse
  (`"música: …"`), como `TtsError::Failed`.
- **Versión fija.** El adaptador comprueba la versión de yt-dlp al arrancar y avisa si no es la esperada
  (D1). yt-dlp se rompe cuando YouTube cambia; fijarlo evita sorpresas y obliga a actualizarlo a propósito.

## 10. Ajustes y binario

```toml
[music]
enabled = false
volume = 50
ytdlp_path = ""                 # vacío: junto al ejecutable
max_queue_size = 50
max_user_songs = 3
user_cooldown_seconds = 30
max_song_duration_minutes = 10
cache_max_mb = 5000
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
habilitada y dice por la consola qué suena. `syon music play <consulta>` resuelve, baja y reproduce una pista
y sale con un código distinto de cero si algo falla, como `syon tts`.

## 11. Plan de parches (tras la aceptación)

Un parche es atómico y deja el repositorio en verde por sí solo.

1. Aceptación: estado de este diseño, índice y los ADR que D1 a D5 pidan.
2. `syon-app`: `MusicQuery`, `Track`, `MusicQueue` y los ajustes `[music]` con sus pruebas.
3. `syon-storage-toml`: la sección `[music]`.
4. `syon-storage-sqlite`: `music.sqlite3` con historial, playlists, búsquedas y cola.
5. `syon-music-ytdlp`, con un programa falso en las pruebas, como `syon-tts-kokoro` tuvo el suyo. Lleva su ADR y
   su fila en `docs/deps.md`.
6. Spike de códecs (D2) y `syon-music-rodio`, con su ADR.
7. `MusicService` en el engine: cola, reproducción, comandos del chat y respuestas.
8. `syon music` en el binario y el arranque desde `run`.
9. Overlay: la publicación de `Music` y, tras P37, los campos `paused` y `requester` (sección 8).
10. Ducking con la voz, si D4 lo incluye.
11. PO token, según D5.
12. Cierre: paridad, `docs/deps.md`, estado, walkthrough y el contraste en vivo.

## 12. Criterio de salida

- `sr` con una búsqueda y con un enlace de YouTube baja, encola y reproduce; un enlace de otro sitio se rechaza.
- La cola respeta cada límite, con su mensaje, y `playlist`, `song`, `skip`, `pause`, `resume` y `volume` hacen lo
  que dice la sección 5, con los permisos de D6.
- El historial, las playlists y (si D7 lo pide) la cola sobreviven a un reinicio; la caché no pasa de su tope.
- El overlay de música muestra la pista, la pausa y el final de la cola.
- Los fallos de red, de yt-dlp y de la descarga no detienen la cola ni a las plataformas.
- Las comprobaciones de [AGENTS.md](../../AGENTS.md) y `cargo deny` en verde, y el contraste en vivo del autor con
  YouTube real (queda anotado en `docs/estado.md`, no cambia el estado del diseño).

## 13. Decisiones del autor

Cada decisión lleva una recomendación; ninguna está tomada.

**D1. Dónde vive yt-dlp.** El ADR-0004 ya lo pone como proceso externo con versión fija. Falta decidir cómo llega
al equipo. Opciones: (A) el usuario lo instala y `ytdlp_path` lo apunta, con comprobación de versión al
arrancar; (B) el instalador de F10 lo empaqueta con su versión y su SHA-256; (C) SYON lo descarga la primera vez.
**Recomendación: A ahora y B en F10**, sin descargas automáticas: ejecutar un binario bajado en caliente sin
comprobar un hash es justo lo que `AGENTS.md` quiere evitar.

**D2. Cómo se decodifica y suena el audio.** Hoy `rodio` solo lee WAV. Opciones: (A) pedir a yt-dlp un `m4a`
(AAC) y activar en `rodio` los decodificadores de `symphonia` que hagan falta, sin otro programa; (B) convertir con
`ffmpeg` (otro proceso externo, y puede ser copyleft según la compilación: pide ADR); (C) reproducir con `mpv`
controlado por su socket, otro proceso externo con pausa, volumen y posición ya hechos. **Recomendación: A, tras un
spike** que confirme con una pista real que la versión de `symphonia` de `rodio` 0.23 decodifica ese `m4a`. Si no
decodifica, C antes que B. No se pudo verificar en este entorno, que no llega a YouTube.

**D3. Un puerto nuevo para la música** (`MusicPlayer`) en vez de ampliar `AudioPlayer`. **Recomendación: nuevo.**

**D4. Ducking y sonoridad.** MiniKick baja la música mientras suena la voz y puede normalizar la sonoridad.
Opciones: ducking en F7 (el engine avisa al reproductor cuando la voz suena), solo ducking, o ninguno hasta F9.
**Recomendación: ducking en F7, que es barato; sonoridad fuera** (pide analizar el audio). Como el TTS va a
cambiar, el ducking se engancha al hecho de que suene la voz y no a un motor concreto.

**D5. PO token.** MiniKick lo genera con un navegador incrustado que SYON no tiene. Opciones: (A) no tenerlo en el
primer tramo: se usan los clientes de reproducción que YouTube sirva sin token y, si no hay audio, el chat recibe
un error claro; (B) un generador externo de versión fija que se enchufe a yt-dlp como complemento, con un spike
previo; (C) un navegador del sistema en modo sin ventana, como proceso externo. **Recomendación: A en los
parches 1 a 10 y un spike de B antes del parche 11.** Es la pieza más frágil de F7 (YouTube la cambia sin avisar)
y no debe bloquear la cola, los comandos ni el overlay. Dependerá de lo que el spike confirme sobre B, que
no está verificado aquí.

**D6. Comandos y permisos.** Nombres configurables en `[music.commands]` con los de la sección 5 por defecto.
Los de control (`skip`, `pause`, `resume` y `volume`) exigen moderador por defecto. MiniKick no lo comprobaba en el
manejador que leí. **Recomendación: moderador, ajustable.**

**D7. Persistir la cola entre arranques**, como MiniKick. **Recomendación: sí, con `persist_queue` para
apagarlo.**

**D8. Defaults de límites** de la sección 6 (50, 3, 30 s, 10 min y 5000 MB). **Recomendación: aceptarlos.**

**D9. Alcance de enlaces:** solo YouTube y búsquedas (sección 9). **Recomendación: sí.** Ampliarlo a otros
servicios es otro diseño.

## 14. Riesgos y pendientes

- **YouTube cambia y yt-dlp se rompe.** La versión fija lo vuelve una decisión, no una sorpresa; el actualizador
  de F10 tendrá que hacerlo con cuidado y con hash.
- **Términos de YouTube.** Bajar audio de YouTube con yt-dlp puede ir contra sus términos, y la música en directo
  tiene derechos de autor que decide el streamer, no SYON. Es el mismo tipo de verificación que ya está pendiente
  antes de F10 para los secretos de aplicación ([estado](../estado.md), «Pendiente de decidir o verificar»); se
  añade ahí al aceptar este diseño.
- **Coordinación con P37.** La sección 8 toca archivos del frente de overlays. Hasta que cierre, F7 no los
  edita.
- **Sin contraste real en este entorno.** Todo lo que toca YouTube, yt-dlp y el audio real se verifica con el
  autor; las pruebas usan un programa falso y un reproductor de pruebas, como la voz.
- **Tamaño de la caché y disco.** 5000 MB es mucho para un portátil; es el valor de MiniKick y es ajustable.
- **Una pista larga o un directo** no debe colgar la cola: el plazo de descarga y la duración máxima lo cubren, y
  un directo (sin duración) se rechaza.
