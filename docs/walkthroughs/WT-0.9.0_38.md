# WT-0.9.0_38: avatares dibujados en el chat (última parte de P91)

## Contexto

Con el almacén, la consulta a las API y el resolutor del engine hechos ([WT-0.9.0_31](WT-0.9.0_31.md),
[WT-0.9.0_32](WT-0.9.0_32.md), [WT-0.9.0_37](WT-0.9.0_37.md)), falta que la interfaz los pida y los dibuje.

## Cambios por capa

Solo `syon-ui`:

- **`models.rs`**: `ChatLine.author_id` (el identificador del autor, que ya traía el evento) y el modelo `AvatarsModel`, igual
  que el de emotes: `request` devuelve los usuarios aún no pedidos, `set` anota el resultado, y cada usuario está en
  `Loading`, `Ready(AvatarImage)` o `Missing`. `AvatarImage` guarda el formato y los bytes en un `Arc<[u8]>`, sin decodificar,
  para que el modelo siga sin depender de GPUI. `UiState.avatars` y `UiMessage::Avatar`.
- **`bridge.rs`**: `EngineBridge::fetch_avatars`, en un hilo propio como `fetch_emote_images`: llama a `Engine::fetch_avatar` por
  cada usuario y avisa `Avatar { key, image }`. Si el engine no entrega avatar (el usuario no tiene o falló la consulta), `image`
  es `None`.
- **`views/chat.rs`**: `request_images` pide además los avatares de los usuarios de las filas visibles, una sola vez cada uno.
  `chat_row` dibuja la imagen con `Avatar::src` (se construye un `gpui::Image` desde los bytes) y, si aún no llegó o no hay,
  deja las iniciales. Un `Missing` no se vuelve a pedir en la sesión; el engine reintenta por su cuenta.
- README de `syon-ui`.

## Verificación

- `cargo fmt --all --check`, `cargo xtask docs-check`.
- No ejecutado, lo ejecuta el autor: compilación, `clippy -D warnings`, pruebas (nuevas en `models.rs`:
  `los_avatares_se_piden_una_sola_vez_y_guardan_su_resultado` y `un_mensaje_de_avatar_se_aplica_al_estado`) y verlo en pantalla
  con Kick y con Twitch conectados.

## Qué mirar al probarlo

- El avatar aparece unos segundos después del primer mensaje de cada usuario y las veces siguientes sale al instante.
- `avatars.sqlite3` en `~/.SYON/cache` y, en el registro, avisos `avatares:` si algo falla (sin sesión, permiso `user:read` de
  Kick, dominio de las fotos).
- Si todos salen con iniciales y el registro no dice nada, la consulta de la plataforma devolvió una lista vacía: serían los
  nombres de los campos de la API o el dominio de confianza.

## Riesgos conocidos

- `gpui::Image::from_bytes` se llama en cada dibujo de cada fila con avatar. Copia unos kilobytes y calcula un hash; GPUI
  guarda la imagen ya decodificada por ese hash. Si se notara, el modelo guardaría el `Arc<Image>` ya construido.
- Los GIF animados se verían quietos o animados según lo que haga `Avatar`; no se ha probado.

## Cierre de P91

Con esto se cierra P91. Quedan dos mejoras opcionales, sin reservar: pedir el avatar de Twitch más pequeño y agrupar las consultas
(hasta 50 por vez) cuando entra mucha gente de golpe.

## Firma

Firmado: Claude-B · 2026-12-10 · base d0c0b7d · parches 0001 a 0003 · concluido
