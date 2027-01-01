# Pantalla de ajustes: páginas, grupos y opciones.
settings-page-connections = Conexiones
settings-page-appearance = Apariencia
settings-page-general = General

settings-connections-group = Plataformas
settings-connections-description = Conecta cada plataforma por separado. Lo que quede conectado se vuelve a conectar solo al abrir SYON.
settings-connections-connect = Conectar
settings-youtube-help = Pega el enlace del directo, o @usuario para seguir los directos del canal. Solo lee el chat.
settings-youtube-placeholder = Enlace del directo o @usuario
settings-connections-disconnect = Desconectar

settings-webhooks-group = Webhooks salientes
settings-webhooks-description = Avisa de suscripciones, seguidores, canjes y más a Discord o a tu propio receptor, con cola, reintentos y firma HMAC.

settings-theme-group = Tema
settings-theme-description = Toca un tema para aplicarlo. «Sistema» sigue al aspecto claro u oscuro del sistema.
settings-theme-system = Sistema
settings-theme-open-folder = Abrir la carpeta

settings-language-group = Idioma
settings-language-title = Idioma de la interfaz
settings-language-description = Los idiomas que trae la aplicación.
settings-language-system = Sistema


settings-window-group = Ventana
settings-background-title = Mantener en segundo plano
settings-background-description = Al cerrar la ventana, SYON se minimiza y sigue funcionando.
settings-quit-title = Salir de SYON
settings-quit-description = Detiene las plataformas y cierra la aplicación.
settings-quit-button = Salir

settings-open = Abrir
settings-open-folder = Abrir carpeta
settings-show-file = Mostrar archivo


settings-files-group = Archivos
settings-files-description = Dónde guarda SYON su configuración y su registro.
settings-files-config-title = Carpeta de configuración
settings-files-settings-title = Archivo de ajustes
settings-files-log-title = Registro de diagnóstico

settings-page-about = Acerca de
settings-about-description = Las herramientas de un streamer de Kick y Twitch en una sola aplicación: chat, comandos, recompensas, música, voz y widgets para OBS.
settings-about-version-title = Versión
settings-update-title = Actualizaciones
settings-update-idle = Comprueba si hay una versión más nueva de SYON.
settings-update-checking = Buscando…
settings-update-current = Tienes la última versión.
settings-update-none = Todavía no se ha publicado ninguna versión.
settings-update-available = Está disponible la versión { $version }.
settings-update-failed = No se pudo comprobar: { $error }
settings-update-check = Buscar
settings-update-download = Descargar
settings-about-links-group = Enlaces
settings-about-repository-title = Repositorio de GitHub
settings-about-repository-description = Código fuente, incidencias y novedades del proyecto.
settings-about-docs-title = Documentación
settings-about-docs-description = Los diseños, las decisiones y el estado del proyecto.
settings-about-license-title = Licencia
settings-about-license-description = GNU GPL v3 o posterior.
settings-about-credits-group = Créditos
settings-about-ui-title = Interfaz
settings-about-ui-description = Dibujada con GPUI y los componentes de GPUI Kit.
settings-about-themes-title = Temas incluidos
settings-about-themes-description = Catppuccin, Gruvbox, macOS Classic y Mellifluous, tomados de gpui-kit, y Rosa Pastel, de SYON.
settings-log-group = Registro
settings-log-description = Cuánto se guarda para poder enviar un informe. Se aplica al reiniciar SYON.
settings-log-days-title = Conservar
settings-log-days-option = { $days ->
    [one] { $days } día
   *[other] { $days } días
}
settings-log-size-title = Tamaño máximo
settings-update-install = Actualizar
settings-update-downloading = Descargando y comprobando…
settings-update-installing = Abriendo el instalador…
settings-check-updates-title = Buscar actualizaciones al abrir
settings-check-updates-description = Al abrir SYON se comprueba si hay una versión nueva y se avisa. Instalarla siempre lo decides tú.
settings-auto-install-title = Instalar actualizaciones automáticamente
settings-auto-install-description = Al abrir SYON, si hay una versión nueva se instala sin preguntar y SYON se reinicia. Solo en Windows y con «Buscar actualizaciones al abrir» activo.
settings-about-updates-group = Actualizaciones
settings-about-notes-group = Novedades
settings-about-notes-new = Novedades de la versión { $version }
settings-about-notes-current = Versión instalada ({ $version })
settings-about-notes-open = Ver novedades
settings-about-notes-loading = Cargando las notas de la versión…
settings-about-notes-empty = Esta versión no trae notas.
settings-about-notes-failed = No se pudieron cargar las notas. Comprueba tu conexión.
settings-about-contributors-group = Hecho con ♥ por
settings-about-contributors-loading = Cargando…
settings-about-contributors-empty = Todavía no hay colaboradores que mostrar.
settings-about-contributors-failed = No se pudo cargar quién contribuye. Comprueba tu conexión.
settings-about-copyright = Copyright © 2026 Contribuidores de SYON. SYON se distribuye sin ninguna garantía. Es software libre y puedes redistribuirlo según los términos de la Licencia Pública General de GNU, versión 3 o posterior.

# Bienvenida
settings-welcome-group = Bienvenida
settings-welcome-title = Volver a ver la bienvenida
settings-welcome-description = Muestra otra vez el menú de primeros pasos: tema, cuentas y objetivos.
settings-welcome-button = Ver ahora
overlay-server-group = Overlays
overlay-server-description = El servidor local que usan las fuentes de navegador de OBS. Los cambios se aplican al reiniciar SYON.
overlay-server-item = Servidor de overlays
overlay-server-port = Puerto
overlay-server-save = Guardar puerto
overlay-server-bad-port = El puerto debe ser un número entre 1 y 65535.
overlay-server-restart = Reinicia SYON para aplicarlo.
overlay-server-token-row = Token de las direcciones
overlay-server-token-row-description = Cambia la clave que llevan las direcciones pegadas en OBS.
overlay-server-token = Regenerar token
overlay-server-token-title = ¿Regenerar el token?
overlay-server-token-description = Al reiniciar SYON, las direcciones pegadas en OBS dejarán de funcionar y tendrás que copiarlas de nuevo.
overlay-server-cancel = Cancelar
obs-group = OBS
obs-description = Recarga los overlays al abrir OBS o SYON, en cualquier orden.
obs-enabled = Conectar con OBS
obs-port = Puerto del WebSocket
obs-password = Contraseña del WebSocket
obs-password-description = En OBS: Herramientas → Ajustes del servidor WebSocket.
obs-status-off = Desconectado. Necesita el servidor de overlays encendido.
obs-status-waiting = Esperando a OBS…
obs-status-bad-password = OBS rechazó la contraseña.
obs-status-connected = Conectado. Overlays recargados: { $count }.
