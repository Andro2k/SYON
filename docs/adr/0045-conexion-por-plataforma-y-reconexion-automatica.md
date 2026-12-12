# ADR-0045: Conexión por plataforma desde Ajustes y reconexión automática

- Estado: Aceptada (pedida por el autor)
- Fecha: 2026-12-10

## Contexto

La pantalla de Conexiones tiene un botón «Conectar plataformas» que arranca todas las que estén `enabled` en
`settings.toml`, y «Detener», que las para todas sin quitarlas del registro del engine (después no se pueden volver a
arrancar: `AlreadyRunning`). `enabled` solo se cambia a mano. El autor pidió que cada plataforma tenga su propio botón
de conexión, con un diálogo que explique los permisos como el de «Allow access» de las aplicaciones web, que las
conexiones vivan dentro de Ajustes y que, al abrir la aplicación, se reconecte sola lo que ya se conectó antes.

## Decisión

- **`enabled` pasa a significar «conectada la última vez»**: se escribe `true` al conectar con éxito y `false` al
  desconectar, desde la interfaz. Sigue siendo la misma clave de `[kick]` y `[twitch]`; quien la edite a mano obtiene
  el mismo efecto de siempre.
- **Conectar una plataforma** deja lista su sesión (en Kick, el inicio de sesión en el navegador; en Twitch lo hace el
  propio arranque), arranca su conector y, si todo sale bien, guarda `enabled = true`. Si algo falla o la persona
  cancela, no se guarda nada y no se reconecta sola.
- **Desconectar** detiene el conector, lo quita del registro del engine (así se puede volver a conectar) y guarda
  `enabled = false`.
- **Kick necesita el canal**: el diálogo de Kick lo pide y se guarda en `[kick] channel`. Twitch escucha el canal de la
  cuenta que inicia sesión y no lo necesita.
- **Al abrir la aplicación** se arrancan las plataformas con `enabled = true`, con las sesiones ya guardadas. Si una
  sesión de Twitch ya no es renovable, el arranque abre el navegador para autorizar, como siempre.
- **El diálogo** (permisos legibles, enlace de autorización copiable y botones «Cancelar» y «Permitir acceso») sale de
  la pantalla de Ajustes → Conexiones; la pantalla de Conexiones deja de existir como destino propio y su contenido
  (estado, avisos de permisos que faltan, errores) pasa a esa página de Ajustes.

## Alternativas

- Una clave nueva (`auto_connect`) además de `enabled`: separa «la quiero conectada» de «lo estuvo la última vez», pero
  duplica el significado y obliga a mantener dos interruptores.
- Dejar el botón «Conectar plataformas» para todas: no permite conectar solo una ni desconectarla.

## Consecuencias

- El engine gana `start_platform`, `stop_platform` y `save_platform`; `start_platforms` pasa a usar la primera.
- Los emisores de chat y los catálogos que una plataforma registró al arrancar no se quitan al desconectarla: si al
  volver a conectar quedan duplicados, hay que desregistrarlos por plataforma en un cambio aparte.
- Quien tenía la pantalla de Conexiones en la barra lateral la encuentra ahora en Ajustes.
