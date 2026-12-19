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
