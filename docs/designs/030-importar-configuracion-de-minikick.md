# Diseño 030: Importar la configuración de MiniKick

- Estado: Implementado ([WT-0.10.1_27](../walkthroughs/WT-0.10.1_27.md); contrastado con un respaldo real por el autor el 2026-12-20, [WT-0.10.1_28](../walkthroughs/WT-0.10.1_28.md)); aceptado el 2026-12-19
- Fecha: 2026-12-19
- Fase: F9 (interfaz)

## Contexto

Quien viene de MiniKick ya armó sus recompensas y comandos, y no debería repetirlos a mano en SYON. MiniKick exporta un
respaldo JSON (`MiniKick_Backup_<fecha>.json`). El de muestra es de la versión 1.6.9 y pesa 1,1 MB, casi todo miniaturas
en base64. Trae `_metadata` (aplicación, versión y fecha) y nueve bloques: `settings` (97 ajustes), `rewards` (48: las
mismas 24 en Kick y en Twitch), `commands` (27), `spam_filters` (6), `timers` (3), `schedules` (3), `widgets` (11),
`playlists` (3, con 7 canciones) y `alerts` (6). SYON es la reescritura de MiniKick ([paridad](../requirements/paridad.md))
y las recompensas y los comandos tienen un equivalente casi directo.

El autor aceptó el diseño el 2026-12-19 con D1 a D5 como se proponían, y cambió D6 y D7: no se importan los ajustes,
las playlists ni los widgets (son preferencias de cada usuario) y los temporizadores sí, para lo cual SYON tiene que
ganarlos primero ([diseño 031](031-mensajes-periodicos.md)).

## Qué se importa y a dónde va

| MiniKick | SYON | Qué pasa |
| --- | --- | --- |
| `rewards`: `platform`, `name`, `filepath`, `volume`, `scale`, `pos_x`, `pos_y`, `is_random_pos` | Asociación de recompensa (`NewMapping`): plataforma, título, medio, volumen, escala y posición (`At` o `Random`) | Se importa. La clave es (plataforma, título). Se descartan `thumbnail_bytes`, `id`, `cost`, `description`, `background_color` e `is_user_input_required`: son de la plataforma y SYON los lee de ella |
| `commands` propios (los que no responden `[PLUGIN_…]`) | `chat.commands` (`ChatCommand`) | Se importa: `trigger` → nombre, `aliases` → alias, `response`, `is_active`, `cooldown`, `apply_kick` y `apply_twitch` → plataformas, `permission` → roles. Si `is_regex`, el patrón está en `aliases` y pasa a `pattern` |
| `commands` con `[PLUGIN_…]` | `chat.builtins` (`BuiltinRule`) | Se importa lo que tiene comando integrado: activo, alias, rol, plataformas y espera de `!sr`, `!skip`, `!song`, `!pause`, `!resume`, `!playlist`, `!vol`, `!so`, `!combo`, `!death`, `!score`, `!topchatters`, `!timer`, `!cronometro`, `!s` y `!gif` |
| `timers`: `name`, `messages`, `is_active`, `interval_online`, `chat_lines`, `apply_kick`, `apply_twitch` | Mensajes periódicos ([diseño 031](031-mensajes-periodicos.md)) | Se importa cuando exista ese diseño. Los que traen `categories` o `keywords` se importan igual, sin ese filtro, y el informe lo avisa |

## Qué no se importa

- **Ajustes** (`settings`: voz, música, chat del overlay y el resto), **widgets** y **playlists**: por decisión del autor,
  cada usuario los configura a su gusto en SYON.
- **Webhooks** (`webhook_endpoints`): las URL vienen cifradas con DPAPI de Windows (`enc:v1:…`); solo la cuenta de Windows
  que exportó puede descifrarlas, así que SYON no puede ni debe. Se vuelven a escribir en Webhooks.
- **Secretos:** `giphy_api_key` (SYON la lee del entorno, [diseño 018](018-gifs-de-giphy-en-el-chat.md)) y
  `youtube_cookie_source`.
- **Sin equivalente en SYON:** filtros de spam con castigo (`spam_filters`), programación de título y categoría
  (`schedules`), TikTok y YouTube como plataformas de chat, y `!systts`, `!ttsmute`, `!ttsblock`, `!skiptts`, `!commands`
  y `!explosion`.
- **Alertas** (`alerts`): el autor decidió que SYON no lleva overlays de alertas de seguimiento.
- **Estado de la ventana** (`window_geometry`, `app_font_size`, `minimize_to_tray`…): es de la aplicación de MiniKick.

Todo lo que se deja queda en el informe final con su motivo.

## Decisiones

- **D1. Dónde.** En Ajustes, una sección «Importar de MiniKick»: se elige el archivo, se ve una vista previa con las
  cantidades por categoría y una casilla para cada una, y se pulsa «Importar». El mismo caso de uso lo ofrece
  `syon import minikick <archivo>`, que por defecto solo muestra la vista previa y escribe con `--apply`.
  *Actualización 2026-12-20, a petición del autor:* Ajustes solo tiene el botón «Elegir respaldo…»; la vista previa, las
  casillas y el informe están en un diálogo que se abre al leer el respaldo, con el cuerpo desplazable y el pie
  («Cancelar» e «Importar», o «Cerrar» al terminar) siempre a la vista. «Del respaldo no entran» y «No se importa» van
  plegadas; «Avisos» abierta. Los fallos salen como aviso.
- **D2. Conflictos.** Si ya existe algo con la misma clave (plataforma y título, nombre de comando, comando integrado o
  nombre de temporizador), **no se toca**: se cuenta como omitido. Una casilla «Reemplazar lo que ya existe» cambia eso.
- **D3. Nada se escribe sin confirmar.** La vista previa lee el archivo y no toca nada. Antes de escribir, SYON copia
  `settings.toml` junto a sí mismo como `settings.toml.antes-de-importar` (las recompensas solo se añaden).
- **D4. Datos de otro equipo.** Las rutas de los medios se conservan tal cual (en el respaldo son `C:/Users/…`) y la vista
  previa marca las que no existen en este equipo. Importar no copia ningún archivo.
- **D5. Dónde vive.** Un crate adaptador nuevo, `syon-import-minikick` (prefijo `syon-import-` en `arch-check`), lee el
  JSON y devuelve un `ImportPlan` que se define en `syon-app` sin dependencias. El engine lo aplica con las funciones que
  ya existen (`add_mapping` y el almacén de ajustes). El parser ignora las claves desconocidas, exige
  `_metadata.app == "MiniKick"` y, ante otra versión, avisa pero sigue. Valida los patrones con el motor de expresiones
  regulares de SYON (sin *look-around*; los cuatro patrones de la muestra lo cumplen) y omite los que no compilan.
- **D6. Alcance y orden** (cambia respecto a la propuesta). Una sola entrega: recompensas, comandos propios y comandos
  integrados. Los temporizadores se suman cuando el [diseño 031](031-mensajes-periodicos.md) esté implementado.
- **D7. Temporizadores** (cambia respecto a la propuesta). Se importan, y para eso SYON los crea con el diseño 031.

## Plan de parches

1. `feat(app)`: `ImportPlan`, sus categorías y las reglas de fusión (conflictos, validación), sin dependencias.
2. `feat(import-minikick)`: crate nuevo con el lector y el mapeo; pruebas con un respaldo sintético, sin datos personales.
3. `feat(engine,syon)`: vista previa y aplicación, copia de `settings.toml` y el comando `syon import minikick`.
4. `feat(ui)`: sección de Ajustes con selector de archivo, vista previa, casillas e informe.
5. Tras el diseño 031: la categoría de temporizadores en el lector y en la aplicación.

## Riesgos

- Los permisos de MiniKick son un único rol mínimo y SYON guarda una lista de roles permitidos: se traducen con la misma
  regla que usa la pantalla de Comandos y se prueba cada caso.
- Un respaldo de otra versión de MiniKick puede traer claves distintas: se ignoran las desconocidas y se avisa.
- Las rutas de los medios apuntan al equipo de origen; en otro equipo las recompensas se importan, pero no suenan hasta
  corregir la ruta.
- La muestra es de un solo usuario: el formato puede tener variantes que aquí no se vieron.
