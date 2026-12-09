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
chat-panel-open = Filtros
chat-panel-title = Filtros del chat
chat-panel-show = Mostrar mensajes de
