# ADR-0034: Listado de las recompensas de puntos de las plataformas detrás de un puerto

- Estado: Propuesta
- Fecha: 2026-12-04

## Contexto

Asociar un medio a una recompensa (`rewards add`) exige escribir su título tal como lo tiene la plataforma, con las
mismas mayúsculas y espacios, porque es lo que SYON compara al recibir un canje. Equivocarse no da error: la
asociación se guarda y el canje se queda sin alerta. Las dos plataformas tienen una API que lista las recompensas
de puntos del canal, así que SYON puede ofrecerlas en una lista para elegir una en lugar de escribirla.

## Decisión

1. `syon-app` define el puerto `RewardCatalog` (`platform()` y `list()`), el modelo `PlatformReward` (identificador,
   título, coste y si está activada), el error `CatalogError` (no disponible, falta un permiso, fallo) y
   `sort_rewards`, que ordena por título sin distinguir mayúsculas y desempata por identificador para que el número
   de una recompensa en la lista sea estable.
2. Cada adaptador lo implementa con la sesión que ya usa para enviar mensajes: Twitch con
   `GET /helix/channel_points/custom_rewards`, con el permiso `channel:read:redemptions` que ya pedía, y Kick con
   `GET /public/v1/channels/rewards`, que exige `channel:rewards:read`.
3. `channel:rewards:read` se añade a `DEFAULT_SCOPES` de Kick. Una sesión guardada sin él no se restaura y se pide
   autorizar de nuevo, igual que con cualquier cambio de permisos ([ADR-0014](0014-oauth-de-kick.md)).
4. El engine guarda un catálogo por plataforma, el de la sesión iniciada, y ofrece `Engine::list_platform_rewards`,
   que entrega el resultado sin bloquear a quien llama. Sin catálogo (plataforma apagada o sin sesión) responde
   `NotAvailable` enseguida.
5. La interfaz es la TUI de `syon run` ([ADR-0032](0032-tui-interactiva-con-ratatui-y-crossterm.md)):
   `/rewards available [kick|twitch]` muestra la lista numerada y `#N` sustituye al título en `add`, `edit` y
   `remove`.
6. Fuera de la TUI, `syon rewards available [kick|twitch]` (P56) lista las mismas recompensas sin arrancar `syon
   run`. `Engine::start_reward_catalogs` prepara solo el catálogo de cada plataforma pedida con la sesión guardada
   (`try_restore`, que nunca abre el navegador): sin credenciales de la aplicación o sin sesión con todos los
   permisos devuelve un error que dice qué falta, y la persona inicia sesión con `syon login`. El comando no
   registra conectores ni emisores de chat, y comparte con la TUI el texto de la lista (`#N` solo tiene sentido
   en la TUI, que guarda la lista entre comandos).

## Alternativas consideradas

- **Pedir `channel:rewards:read` como permiso opcional**, sin obligar a autorizar de nuevo: con una sesión que ya
  cubre los permisos obligatorios, `syon login kick` la reutiliza y no hay forma de conseguir el permiso nuevo sin
  cerrar la sesión a mano. Se descartó por no tener salida para quien ya inició sesión.
- **Crear o modificar recompensas en la plataforma** (`channel:rewards:write`): fuera de alcance; SYON solo lee.

## Consecuencias

- Quien ya tenía sesión de Kick tiene que autorizar de nuevo una vez, en el siguiente arranque.
- Las recompensas de puntos de Twitch solo existen en canales afiliados o socios: en otro canal Twitch responde un
  403 y SYON lo explica.
- Los nombres de campo y los permisos de las dos API salen de su documentación y de clientes de terceros; no se han
  contrastado en vivo (P55). Un campo que falte se trata como ausente, no se inventa.
- No hay dependencias nuevas.
