# WT-0.9.0_32: consulta de avatares a Kick y a Twitch (segunda parte de P91)

## Contexto

Con el almacén listo ([WT-0.9.0_31](WT-0.9.0_31.md)), falta saber de dónde sale la dirección de cada avatar. Pensaba que el
mensaje de Kick la traería, pero el adaptador lee el feed en tiempo real (ADR-0015), que no manda la foto, y el de Twitch
tampoco. Por eso las dos plataformas la piden a su API de usuarios, y `ChatMessage` no cambia: se evita tocar los 28
sitios que lo construyen.

## Cambios por capa

- **`syon-app`**, `avatar_directory.rs` (nuevo): el puerto `AvatarDirectory` (`platform`, `lookup`), `AvatarUrl`,
  `AvatarLookupError`, `MAX_LOOKUP_BATCH` (50) e `is_trusted_avatar_url`. Esta última solo da por buena una dirección
  `https` cuyo dominio sea el de la plataforma o un subdominio (`kick.com`, `jtvnw.net`), sin usuario, puerto, espacios ni
  barras invertidas.
- **`syon-platform-kick`**: `KickApi::user_avatars` (`GET /users?id=..`, permiso `user:read`, que ya se pide) y
  `KickAvatarDirectory`.
- **`syon-platform-twitch`**: `TwitchApi::user_avatars` (`GET /helix/users?id=..`, vale cualquier token de usuario) y
  `TwitchAvatarDirectory`.
- Los dos adaptadores siguen el patrón de los catálogos de recompensas: reusan el `TokenManager`, renuevan el token una
  vez si dan 401, no filtran el token en los errores y no preguntan nada si no hay ids válidos. Mandan solo ids
  numéricos, como mucho 50, y devuelven solo a los usuarios pedidos que tienen foto de confianza.

## Verificación

- Compilado y probado por mí: `cargo test` de `syon-app` (168), `syon-platform-kick` (107) y `syon-platform-twitch` (101),
  con 11 pruebas nuevas, y `cargo clippy --all-targets -D warnings` de los tres. También `fmt`, `docs-check` y `arch-check`.
- No ejecutado: contra las API reales. Las respuestas de prueba imitan las que documentan Kick y Twitch, pero nadie las ha
  visto de verdad.

## Pendiente (P91)

1. En el engine, un servicio que reciba los autores de los mensajes, mire el `AvatarStore`, pregunte al directorio por
   los que faltan o están viejos (`is_stale`), descargue la imagen con tope de 256 KiB, deduzca su formato por los bytes,
   guarde, y limpie con `prune(prune_cutoff(ahora))` al arrancar. El directorio hay que construirlo donde ya se construyen
   los catálogos de recompensas.
2. La interfaz pide el avatar por el puente, como los emotes, y lo dibuja en lugar de las iniciales.
3. Twitch sirve el avatar a 300×300. Queda por ver si conviene pedirlo más pequeño cambiando el tamaño de la dirección.

## Riesgos conocidos

- El nombre de los campos (`profile_picture` en Kick, `profile_image_url` en Twitch) y el límite de 50 ids por consulta están
  tomados de memoria de la documentación. Si una plataforma cambia algo, la consulta devolverá una lista vacía y no un error.
- Los dominios de confianza son `kick.com` y `jtvnw.net`. Si Kick sirve las fotos desde otro, no se descargarán; se ve al
  probar y se corrige en una línea.

## Firma

Firmado: Claude-B · 2026-12-10 · base a14272d · parches 0001 a 0003 · concluido
