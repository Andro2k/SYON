# Pantalla de Chat.
chat-target-all = Enviar a: todas las plataformas
chat-target-one = Enviar a: { $platform }
chat-both-platforms = Ambas plataformas
chat-send = Enviar
chat-choose-platform = Elegir a qué plataforma enviar
chat-placeholder = Escribe un mensaje…
chat-jump-to-latest = Ir al último mensaje
chat-deleted-by-platform = La plataforma borró este mensaje

chat-role-broadcaster = Streamer
chat-role-moderator = Moderador
chat-role-vip = VIP
chat-role-subscriber = Suscriptor

# Contadores de la barra de la lista.
chat-count =
{ $count ->
[one] { $count } mensaje
*[other] { $count } mensajes
}
chat-count-with-evicted =
{ $shown ->
[one] { $shown } mensaje
*[other] { $shown } mensajes
} · { $evicted ->
[one] { $evicted } antiguo descartado
*[other] { $evicted } antiguos descartados
}

# Errores de envío.
chat-send-failed = No se pudo lanzar el envío: { $error }
chat-not-sent-to = No se envió a { $platform }: { $reason }

# Panel lateral del chat.
chat-panel-open = Panel
chat-panel-show = Mostrar mensajes de
chat-tab-moderation = Moderación
chat-tab-spam = Antispam
chat-tab-overlay = Overlay
chat-tab-view = Vista

chat-add = Añadir
chat-remove = Quitar
chat-mute-user = Silenciar usuario
chat-muted-already = Usuario silenciado
chat-muted-title = Usuarios silenciados
chat-muted-explain = Sus mensajes se siguen viendo, pero no activan comandos ni widgets.
chat-mute-hint = Nombre de usuario
chat-words-title = Palabras prohibidas
chat-words-explain = Un mensaje que contenga alguna no ejecuta comandos ni se lee en voz alta. No se borra del chat.
chat-word-hint = Palabra o frase

chat-spam-explain = Limitan cada cuánto responde SYON. No borran mensajes ni sancionan a nadie.

chat-overlay-explain = Añade el chat a OBS como fuente de navegador.
chat-overlay-commands = Mostrar también los comandos
chat-overlay-alerts = Avisos de suscripción y regalos
chat-overlay-roles = Etiquetas de rol
chat-overlay-mark = Marca de plataforma
chat-overlay-time = Hora
chat-overlay-duration = Tiempo en pantalla
chat-overlay-always = Siempre
chat-overlay-flow = Dirección del flujo
chat-overlay-flow-up = Arriba
chat-overlay-flow-down = Abajo
chat-overlay-flow-row = Horizontal
chat-overlay-copy = Copiar dirección
chat-overlay-copied = Dirección copiada
chat-overlay-connected = Pantallas de overlay conectadas: { $count }
chat-overlay-off = El servidor de overlays está apagado. Actívalo en la sección [overlay] de settings.toml y reinicia SYON.
chat-empty = Todavía no hay mensajes. Aparecerán aquí cuando alguien escriba.
