# ADR-0029: Cliente propio de YouTube para la música, sin yt-dlp ni navegador

- Estado: Aceptada por el autor el 2026-12-03, al aceptar el [diseño 011](../designs/011-musica-y-playlists.md)
- Fecha: 2026-12-03

## Contexto

El punto 5 de [ADR-0004](0004-politica-de-dependencias.md) manda ejecutar como proceso externo, con versión fija y
detrás de un trait, lo que dependa de Python o de un navegador, y cita yt-dlp y la generación del PO token. La
primera versión del diseño 011 lo seguía: yt-dlp para buscar y bajar el audio a una caché en disco.

El 2026-12-03 el autor prefirió el enfoque de Sonora, por los términos de YouTube: un cliente propio que reproduce
en streaming, sin yt-dlp y sin archivos de audio en disco. Sonora y su cliente `ytmusic-rs` son
GPL-3.0-or-later, así que se toman sus ideas y no su código (diseño 011, secciones 3 y 10). El repositorio de SYON
no declara hoy ninguna licencia.

## Decisión

1. La música de YouTube se obtiene con un cliente propio, el adaptador `syon-music-youtube`, que habla con YouTube
   como **invitado** detrás del puerto `TrackSource` de `syon-app`. No hay yt-dlp, ni otro proceso externo, ni
   cuenta de Google.
2. El audio se lee por rangos acotados con reintentos y renovación de la URL, y **vive solo en memoria**: no hay
   caché de audio ni archivos temporales de audio en disco, y una prueba lo comprueba.
3. El cliente solo habla con hosts de YouTube y de su servidor de medios, también en las redirecciones y en las URLs
   que vengan en sus respuestas. El texto de un espectador nunca llega al cliente como una URL: solo como el
   identificador de un vídeo o como una búsqueda (diseño 011, sección 10).
4. No hay PO token ni navegador oculto. El cliente usa los clientes de reproducción que YouTube sirve sin token y,
   si ninguno sirve, el chat recibe un error claro. Los nombres y las versiones de esos clientes van como
   constantes en un solo sitio del adaptador.
5. El punto 5 de ADR-0004 deja de aplicar a YouTube y sigue valiendo para cualquier otra pieza que dependa de
   Python o de un navegador. El resto de ADR-0004 (ADR previo a cada dependencia relevante, fila en
   `docs/deps.md`, `cargo deny` y `cargo machete`) sigue aplicando al cliente.
6. Quedan fuera de este ADR, y cada una tendrá el suyo cuando haya contraste en vivo con YouTube: la decodificación
   y la reproducción (las funciones de `rodio` y los códecs de `symphonia`, D2 del diseño) y el motor de JavaScript
   para URLs cifradas, solo si hiciera falta (D10).
7. El cliente se escribe a partir del comportamiento descrito en el diseño, sin copiar código de Sonora ni de
   `ytmusic-rs`.

## Alternativas consideradas

- **yt-dlp como proceso externo y caché de audio en disco** (la primera versión del diseño 011, que es lo que
  hace MiniKick): lo reparte una comunidad grande, pero baja archivos de audio a disco, que es justo lo que el
  autor quiere evitar por los términos de YouTube. Se descarta.
- **Navegador oculto para el PO token**, como Sonora y MiniKick: SYON no tiene motor de navegador, la página pesa
  unos 270 MiB y añade una dependencia de sistema. Se descarta en F7; si los clientes sin token dejan de servir,
  se vuelve a plantear con otro ADR.
- **Reproductor oficial incrustado de YouTube en una página del servidor de overlays (OBS):** es la única opción que
  no toca la API interna de YouTube, pero ata el sonido a OBS abierto, a los anuncios y a que el vídeo permita
  incrustarlo. Queda como plan B si el cliente propio deja de funcionar (diseño 011, D1, opción C).
- **Streaming progresivo con un decodificador que no busca, como Sonora:** empieza a sonar antes, pero exige
  probablemente una bifurcación de `rodio` y más mantenimiento. En F7 la pista entera se lee a memoria antes de
  decodificarla (diseño 011, D2).

## Consecuencias

- SYON asume mantener el cliente al día con YouTube, que cambia su API interna sin avisar; con yt-dlp ese trabajo
  lo repartía su comunidad. El diseño lo mitiga con un solo sitio donde actualizar los clientes y con un error
  claro en el chat.
- El riesgo con los términos de YouTube baja, pero no desaparece: el cliente sigue usando la API interna y no
  documentada. El diseño 011 (sección 10) dice qué evita el enfoque y qué no. Se anota en «Pendiente de decidir o
  verificar» de `docs/estado.md`.
- Este ADR no añade ninguna dependencia: `reqwest` y `serde_json` ya están en el workspace. Lo que el adaptador
  necesite además se registra, con su ADR y su fila de `docs/deps.md`, en el parche que lo añada.
- `arch-check` ya reconoce el prefijo `syon-music-`: el crate nuevo no necesita cambios allí.
- Hasta el contraste en vivo con el autor (parche 6 del diseño) no se sabe qué clientes sirven audio sin token hoy.
