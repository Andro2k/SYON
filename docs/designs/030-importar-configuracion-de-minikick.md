# Diseño 030: Importar la configuración de MiniKick

- Estado: Propuesto
- Fecha: 2026-12-19
- Fase: F9 (interfaz)

## Contexto

Quien viene de MiniKick ya armó sus recompensas, comandos y ajustes, y no debería repetirlos a mano en SYON. MiniKick
exporta un respaldo JSON (`MiniKick_Backup_<fecha>.json`). El de muestra es de la versión 1.6.9 y pesa 1,1 MB, casi todo
miniaturas en base64. Trae `_metadata` (aplicación, versión y fecha) y nueve bloques: `settings` (97 ajustes), `rewards`
(48: las mismas 24 en Kick y en Twitch), `commands` (27), `spam_filters` (6), `timers` (3), `schedules` (3), `widgets`
(11), `playlists` (3, con 7 canciones) y `alerts` (6). SYON es la reescritura de MiniKick
([paridad](../requirements/paridad.md)) y muchos de esos datos tienen un equivalente casi directo.

## Qué se importa y a dónde va

| MiniKick | SYON | Qué pasa |
| --- | --- | --- |
| `rewards`: `platform`, `name`, `filepath`, `volume`, `scale`, `pos_x`, `pos_y`, `is_random_pos` | Asociación de recompensa (`NewMapping`): plataforma, título, medio, volumen, escala y posición (`At` o `Random`) | Se importa. La clave es (plataforma, título). Se descartan `thumbnail_bytes`, `id`, `cost`, `description`, `background_color` e `is_user_input_required`: son de la plataforma y SYON los lee de ella |
| `commands` propios (los que no responden `[PLUGIN_…]`) | `chat.commands` (`ChatCommand`) | Se importa: `trigger` → nombre, `aliases` → alias, `response`, `is_active`, `cooldown`, `apply_kick` y `apply_twitch` → plataformas, `permission` → roles. Si `is_regex`, el patrón está en `aliases` y pasa a `pattern` |
| `commands` con `[PLUGIN_…]` | `chat.builtins` (`BuiltinRule`) | Se importa lo que tiene comando integrado: activo, alias, rol, plataformas y espera de `!sr`, `!skip`, `!song`, `!pause`, `!resume`, `!playlist`, `!vol`, `!so`, `!combo`, `!death`, `!score`, `!topchatters`, `!timer`, `!cronometro`, `!s` y `!gif` |
| `settings`: `tts_enabled`, `tts_read_name`, `tts_use_command`, `tts_platform_*`, `tts_ignored_users` | `tts`: `enabled`, `read_author`, `use_command`, `platforms`, `ignored_users` | Se importa |
| `settings`: `tts_provider` y `tts_voice_web` / `tts_voice_local` | `tts.engine` y la voz de Edge o de Windows | `web` → Edge con la misma voz (`es-CL-CatalinaNeural` es un nombre de voz de Edge). `local` → Windows si se encuentra la voz. `piper` → SYON no tiene Piper: se deja el motor actual y se avisa |
| `settings`: `music_service_enabled`, `music_volume`, `youtube_max_queue_size`, `youtube_max_user_songs`, `youtube_max_song_duration` | `music`: `enabled`, `volume`, `max_queue_size`, `max_user_songs`, `max_song_duration_minutes` | Se importa |
| `settings`: `chat_overlay_hide_commands`, `_show_platform`, `_show_time`, `_show_badges` | `overlay.chat`: `hide_commands`, `show_platform`, `show_time`, `show_roles` | Se importa. El resto de `chat_overlay_*` (temas por orientación, desvanecido, animaciones) no tiene equivalente directo y se deja |
| `widgets`: `is_active`, `command`, plantilla del shoutout | `overlay.widgets`: widgets activos, `*_command`, `shoutout_response` | Se importa. La plantilla usa `{target}` y SYON usa `{channel}`: se traduce; con un marcador desconocido se omite y se avisa |
| `playlists` | Playlists de música (`Playlist`) | Se importa cada playlist con sus canciones, por la URL de YouTube |

## Qué no se importa

- **Webhooks** (`webhook_endpoints`): las URL vienen cifradas con DPAPI de Windows (`enc:v1:…`); solo la cuenta de
  Windows que exportó puede descifrarlas, así que SYON no puede ni debe. Se vuelven a escribir en Webhooks.
- **Secretos:** `giphy_api_key` (SYON la lee del entorno, [diseño 018](018-gifs-de-giphy-en-el-chat.md)) y
  `youtube_cookie_source`.
- **Sin equivalente en SYON:** filtros de spam con castigo (`spam_filters`), mensajes periódicos (`timers`),
  programación de título y categoría (`schedules`), TikTok y YouTube como plataformas de chat, y `!systts`, `!ttsmute`,
  `!ttsblock`, `!skiptts`, `!commands` y `!explosion`.
- **Alertas** (`alerts`): el autor decidió que SYON no lleva overlays de alertas de seguimiento.
- **Estado de la ventana** (`window_geometry`, `app_font_size`, `minimize_to_tray`…): es de la aplicación de MiniKick.

Todo lo que se deja queda en el informe final con su motivo, y los textos de los `timers` se copian ahí para que no se
pierdan.

## Decisiones

- **D1. Dónde.** En Ajustes, una sección «Importar de MiniKick»: se elige el archivo, se ve una vista previa con las
  cantidades por categoría y una casilla para cada una, y se pulsa «Importar». El mismo caso de uso lo ofrece `syon
  import minikick <archivo>`, que por defecto solo muestra la vista previa y escribe con `--apply`.
- **D2. Conflictos.** Si ya existe algo con la misma clave (plataforma y título, nombre de comando, comando integrado o
  nombre de playlist), **no se toca**: se cuenta como omitido. Una casilla «Reemplazar lo que ya existe» cambia eso.
- **D3. Nada se escribe sin confirmar.** La vista previa lee el archivo y no toca nada. Antes de escribir, SYON copia
  `settings.toml` junto a sí mismo como `settings.toml.antes-de-importar` (las recompensas y las playlists solo se
  añaden).
- **D4. Datos de otro equipo.** Las rutas de los medios se conservan tal cual (en el respaldo son `C:/Users/…`) y la
  vista previa marca las que no existen en este equipo. Importar no copia ningún archivo.
- **D5. Dónde vive.** Un crate adaptador nuevo, `syon-import-minikick` (prefijo `syon-import-` en `arch-check`), lee el
  JSON y devuelve un `ImportPlan` que se define en `syon-app` sin dependencias. El engine lo aplica con las funciones
  que ya existen (`add_mapping`, el almacén de ajustes y `save_playlist`). El parser ignora las claves desconocidas,
  exige `_metadata.app == "MiniKick"` y, ante otra versión, avisa pero sigue. Valida los patrones con el motor de
  expresiones regulares de SYON (sin *look-around*; los cuatro patrones de la muestra lo cumplen) y omite los que no
  compilan.
- **D6. Orden.** Primera entrega: recompensas, comandos propios, comandos integrados y los ajustes de voz, música y
  chat. Segunda: playlists y widgets. La primera ya cubre lo más largo de rehacer a mano (48 recompensas).
- **D7. Lo que falta en SYON.** Los mensajes periódicos son lo único de la lista con uso real en la muestra (3
  temporizadores de enlaces). Si el autor los quiere, va aparte como diseño nuevo; esta importación no los crea.

## Plan de parches (tras aceptar el diseño)

1. `feat(app)`: `ImportPlan`, sus categorías y las reglas de fusión (conflictos, validación), sin dependencias.
2. `feat(import-minikick)`: crate nuevo con el lector y el mapeo; pruebas con un respaldo sintético, sin datos
   personales.
3. `feat(engine,syon)`: vista previa y aplicación, copia de `settings.toml` y el comando `syon import minikick`.
4. `feat(ui)`: sección de Ajustes con selector de archivo, vista previa, casillas e informe.
5. Segunda entrega: playlists y widgets en los mismos pasos.

## Riesgos

- Los permisos de MiniKick son un único rol mínimo y SYON guarda una lista de roles permitidos: se traducen con la misma
  regla que usa la pantalla de Comandos y se prueba cada caso.
- Un respaldo de otra versión de MiniKick puede traer claves distintas: se ignoran las desconocidas y se avisa.
- Las rutas de los medios apuntan al equipo de origen; en otro equipo las recompensas se importan, pero no suenan hasta
  corregir la ruta.
- La muestra es de un solo usuario: el formato puede tener variantes que aquí no se vieron.
