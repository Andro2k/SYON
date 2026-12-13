# Webhooks salientes: panel de Ajustes → Conexiones y formulario de un destino nuevo.
webhooks-loading = Leyendo los destinos…
webhooks-read-failed = No se pudieron leer los destinos: { $reason }
webhooks-empty = Aún no hay ningún destino. Añade uno para que SYON avise a Discord o a tu propio receptor.
webhooks-launch-failed = No se pudo lanzar la orden: { $error }
webhooks-error-not-found = Ese destino ya no existe.

webhooks-add = Añadir webhook
webhooks-refresh = Actualizar
webhooks-test = Probar
webhooks-remove = Quitar
webhooks-remove-title = ¿Quitar el destino { $name }?
webhooks-remove-description = SYON dejará de enviarle eventos. La dirección y el secreto se borran de webhooks.toml.
webhooks-cancel = Cancelar
webhooks-save = Guardar

webhooks-status-active = Activo
webhooks-status-disabled = Desactivado
webhooks-signed = firma con secreto
webhooks-unsigned = sin firma

webhooks-test-sending = Enviando la prueba…
webhooks-test-ok = Prueba correcta: el destino respondió { $status } en { $millis } ms.
webhooks-test-failed = Prueba fallida ({ $millis } ms): { $reason }
webhooks-test-status = el destino respondió { $status }

webhooks-format-generic = Genérico
webhooks-platform-app = SYON

webhooks-event-subscription = Suscripción
webhooks-event-sub-gift = Suscripciones regaladas
webhooks-event-follow = Seguidor nuevo
webhooks-event-followers = Total de seguidores
webhooks-event-reward = Recompensa canjeada
webhooks-event-stream-started = Directo iniciado
webhooks-event-stream-ended = Directo terminado
webhooks-event-chat = Mensaje de chat
webhooks-event-music = Canción
webhooks-event-test = Prueba

webhooks-form-title = Nuevo webhook
webhooks-form-name = Nombre
webhooks-form-name-hint = Por ejemplo, Discord del canal
webhooks-form-url = Dirección
webhooks-form-url-hint = Una dirección http o https. De un destino guardado solo se muestra el host; Discord exige https.
webhooks-form-format = Formato de la carga
webhooks-form-secret = Secreto de firma
webhooks-form-secret-hint = Se generó uno nuevo: cópialo ahora en tu receptor, porque no se vuelve a mostrar. Déjalo vacío para no firmar.
webhooks-form-events = Eventos que recibe
webhooks-form-platforms = Orígenes

webhooks-edit = Editar
webhooks-edit-title = Editar { $name }
webhooks-form-url-keep = Sin cambios ({ $host })
webhooks-form-url-edit-hint = Déjala vacía para conservar la dirección guardada; escribe una nueva para cambiarla. Por seguridad no se vuelve a mostrar.
webhooks-form-secret-keep = Sin cambios (firma con secreto)
webhooks-form-secret-none = Sin cambios (sin firma)
webhooks-form-secret-edit-hint = Déjalo vacío para conservar el secreto actual. Escribe uno o genera uno nuevo para cambiarlo; no se vuelve a mostrar.
webhooks-form-secret-generate = Generar
webhooks-form-secret-remove = Quitar la firma
