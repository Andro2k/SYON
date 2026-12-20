# Avisos que salen arriba a la derecha cuando ocurre un evento del canal (seguidor, suscripción, regalo, canje y directo).
toast-followed-title = Nuevo seguidor
toast-followed-message = { $user } empezó a seguirte en { $platform }.

toast-subscription-title = Suscripción
toast-subscription-message = { $months ->
[one] { $user } se suscribió en { $platform }.
*[other] { $user } se suscribió en { $platform }: { $months } meses.
}

toast-gifted-title = Suscripciones regaladas
toast-gifted-message = { $gifter } regaló { $count ->
[one] una suscripción
*[other] { $count } suscripciones
} en { $platform }.

toast-reward-title = Recompensa canjeada
toast-reward-message = { $user } canjeó «{ $title }» en { $platform }.

toast-stream-started-title = Directo iniciado
toast-stream-started-message = Empezó el directo en { $platform }.
toast-stream-started-titled = Empezó el directo en { $platform }: { $title }

toast-stream-ended-title = Directo terminado
toast-stream-ended-message = El directo de { $platform } terminó.

toast-connected-title = Plataforma conectada
toast-connected-message = { $platform } está conectada.

toast-command-created-title = Comando creado
toast-command-created-message = Se creó { $name }.
toast-command-edited-title = Comando editado
toast-command-edited-message = Se guardaron los cambios de { $name }.
toast-command-deleted-title = Comando eliminado
toast-command-deleted-message = Se eliminó { $name }.
toast-command-enabled-title = Comando activado
toast-command-enabled-message = { $name } ya responde en el chat.
toast-command-disabled-title = Comando desactivado
toast-command-disabled-message = { $name } dejó de responder en el chat.

toast-mapping-created-title = Recompensa creada
toast-mapping-created-message = Se asoció «{ $title }» de { $platform } a un medio.
toast-mapping-edited-title = Recompensa editada
toast-mapping-edited-message = Se guardaron los cambios de «{ $title }» en { $platform }.
toast-mapping-deleted-title = Recompensa eliminada
toast-mapping-deleted-message = Se quitó la asociación de «{ $title }» en { $platform }.

toast-update-title = Hay una versión nueva
toast-update-message = SYON { $version } está disponible. Instálala desde Ajustes → Acerca de.
toast-updating-title = Actualizando SYON
toast-updating-message = Descargando la nueva versión. SYON se cerrará y volverá a abrirse al terminar.
toast-update-failed-title = No se pudo actualizar
toast-update-failed-message = { $error }

toast-webhook-created-title = Webhook creado
toast-webhook-created-message = Se añadió el destino «{ $name }».
toast-webhook-edited-title = Webhook editado
toast-webhook-edited-message = Se guardaron los cambios de «{ $name }».
toast-webhook-deleted-title = Webhook eliminado
toast-webhook-deleted-message = Se quitó el destino «{ $name }».
toast-webhook-enabled-title = Webhook activado
toast-webhook-enabled-message = «{ $name }» vuelve a recibir eventos.
toast-webhook-disabled-title = Webhook desactivado
toast-webhook-disabled-message = «{ $name }» dejó de recibir eventos.
toast-webhook-test-ok-title = Prueba enviada
toast-webhook-test-ok-message = «{ $name }» respondió bien a la prueba.
toast-webhook-test-failed-title = La prueba falló
toast-webhook-test-failed-message = «{ $name }» no respondió bien a la prueba. El detalle está en Webhooks.

toast-timer-created-title = Temporizador creado
toast-timer-created-message = Se creó { $name }.
toast-timer-edited-title = Temporizador editado
toast-timer-edited-message = Se guardaron los cambios de { $name }.
toast-timer-deleted-title = Temporizador eliminado
toast-timer-deleted-message = Se eliminó { $name }.
toast-timer-enabled-title = Temporizador activado
toast-timer-enabled-message = { $name } vuelve a enviar mensajes al chat.
toast-timer-disabled-title = Temporizador desactivado
toast-timer-disabled-message = { $name } dejó de enviar mensajes al chat.

toast-music-title = Música
toast-music-failed-title = No se pudo con la música

toast-voice-downloaded-title = Voz descargada
toast-voice-downloaded-message = La voz { $name } ya se puede usar.
toast-voice-removed-title = Voz eliminada
toast-voice-removed-message = Se borró la voz { $name } de este equipo.
toast-voice-failed-title = Error con la voz
toast-voice-failed-message = { $error }

toast-disconnected-title = Plataforma desconectada
toast-disconnected-message = { $platform } se desconectó.

toast-reward-save-failed-title = No se pudo guardar la recompensa
toast-reward-save-failed-message = { $error }

toast-chat-not-sent-title = Mensaje no enviado
toast-chat-not-sent-message = No se envió a { $platform }: { $reason }
toast-chat-no-platform-title = Sin plataformas conectadas
toast-chat-no-platform-message = Conecta Kick o Twitch en Ajustes → Conexiones para enviar mensajes.
toast-chat-send-failed-title = No se pudo enviar
toast-chat-send-failed-message = No se pudo lanzar el envío: { $error }

toast-settings-failed-title = No se guardaron los ajustes
toast-settings-failed-message = { $error }
toast-import-failed-title = No se pudo importar el respaldo
toast-import-failed-message = { $error }
toast-rewards-failed-title = Error en las recompensas
toast-rewards-failed-message = { $error }
toast-webhook-failed-title = Error en los webhooks
toast-webhook-failed-message = { $error }

toast-log-copied-title = Línea copiada
toast-log-copied-message = La línea del registro está en el portapapeles.

toast-report-sent-title = Reporte enviado
toast-report-sent-message = Gracias: el reporte llegó a quien mantiene SYON.
toast-report-saved-title = Reporte guardado
toast-report-saved-message = Se guardó { $name }.
toast-report-failed-title = El reporte falló
toast-report-failed-message = { $error }

# Pantalla de notificaciones: el historial de avisos de la sesión.
notifications-title = Notificaciones
notifications-lead = Aquí quedan los avisos de esta sesión por si no llegaste a verlos. Se vacían al cerrar SYON.
notifications-count = Avisos guardados: { $count }
notifications-clear = Vaciar todas
notifications-dismiss = Quitar
notifications-empty-title = No hay notificaciones
notifications-empty-lead = Cuando llegue un aviso (seguidores, suscripciones, canjes…) lo verás aquí aunque se haya cerrado solo.
notifications-age-now = Ahora mismo
notifications-age-minutes = Hace { $count } min
notifications-age-hours = Hace { $count } h
notifications-age-days = Hace { $count } d
