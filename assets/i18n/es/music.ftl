# Pantalla de Música: lo que suena, pedir una pista, la cola y las playlists.
music-enabled = Activar música
music-overlay-copy = Copiar overlay
music-overlay-copied = Overlay copiado
music-overlay-size = Tamaño del overlay
music-overlay-layout-wide = Ancho
music-overlay-layout-square = Cuadrado
music-overlay-layout-compact = Compacto
music-overlay-layout-bar = Barra
music-disabled = La música está desactivada. Actívala con el interruptor de abajo o desde Ajustes.
music-loading = Leyendo las playlists…
music-launch-failed = No se pudo lanzar la orden: { $error }
music-streamer = Streamer
music-cancel = Cancelar
music-delete = Borrar

music-nothing-playing = No suena nada. Pide una pista o manda una playlist a la cola.
music-paused = En pausa
music-requested-by = Pedida por { $name }
music-pause = Pausar
music-resume = Reanudar
music-skip = Saltar
music-previous = Anterior
music-shuffle = Aleatorio
music-repeat-off = Repetir: desactivado
music-repeat-all = Repetir la cola
music-repeat-one = Repetir esta pista
music-last-failure = La última pista falló: { $reason }

music-request-title = Pedir una pista
music-request-hint = Busca una canción o pega un enlace de YouTube
music-request = Añadir a la cola

music-queue-title = Cola ({ $count })
music-queue-empty = No hay pistas esperando.

music-playlists-title = Playlists
music-playlists-empty = Aún no hay ninguna playlist. Crea una con el nombre que quieras.
music-playlists-read-failed = No se pudieron leer las playlists: { $reason }
music-playlist-name-hint = Nombre de la playlist nueva
music-playlist-create = Crear
music-playlist-add-hint = Busca una canción o pega un enlace para añadirla
music-playlist-add = Añadir
music-playlist-play = Reproducir
music-playlist-play-first = Reproducir primero
music-playlist-remove = Quitar
music-playlist-empty = Esta playlist no tiene pistas.
music-delete-title = ¿Borrar la playlist { $name }?
music-delete-description = Se borra con todas sus pistas. La cola no cambia.

music-feedback-disabled = La música está desactivada.
music-feedback-queued = «{ $title }» entra a la cola en la posición { $position }.
music-feedback-created = Playlist { $name } creada.
music-feedback-deleted = Playlist { $name } borrada.
music-feedback-added = «{ $title }» añadida a { $name }.
music-feedback-removed = «{ $title }» quitada de { $name }.
music-feedback-playlist-queued = { $name }: { $queued } en la cola, { $skipped } sin entrar.

music-now-title = Sonando ahora
music-recent-title = Reproducidas hace poco
music-recent-empty = Aún no ha sonado nada. Lo que suene aparecerá aquí.
music-trending-title = Tendencias
music-trending-empty = Todavía no hay suficientes reproducciones para un ranking.
music-plays = { $count } reproducciones
music-queue-remove = Quitar de la cola
music-queue-save = Añadir a una playlist
music-queue-no-playlists = Crea primero una playlist
music-playlist-count = { $count ->
    [one] { $count } canción
   *[other] { $count } canciones
}
music-limits = Límites de pedidos
music-limit-queue = Canciones en la cola como máximo
music-limit-user = Canciones en espera por persona
music-limit-cooldown = Segundos de espera entre pedidos de una persona
music-limit-duration = Minutos máximos por canción
music-limit-size = Tamaño máximo por canción (MB)
music-limit-persist = Conservar la cola al cerrar SYON
