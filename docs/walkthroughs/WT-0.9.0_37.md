# WT-0.9.0_37: descarga y resolución de avatares (tercera parte de P91)

## Contexto

Con el almacén ([WT-0.9.0_31](WT-0.9.0_31.md)) y la consulta a las API ([WT-0.9.0_32](WT-0.9.0_32.md)) hechos, falta lo que
las une: pedir la dirección, bajar la imagen, guardarla y renovarla, y ofrecerlo a la interfaz.

## Cambios por capa

- **`syon-app`**: el puerto `AvatarFetcher` (descarga una dirección de confianza y devuelve formato y bytes) y el caso de
  uso `AvatarResolver`. `resolve(clave, ahora)` lee el almacén; si el avatar está reciente lo devuelve sin más. Si falta o
  tiene 7 días o más, pregunta a la consulta de su plataforma: con la misma dirección solo renueva la fecha, con otra baja la
  imagen nueva. Un usuario ya en curso no se reserva dos veces; uno sin avatar se deja en paz 10 minutos y tras un fallo
  2 minutos. Devuelve `Resolution { avatar, warning, updated }`: un fallo nunca quita lo ya guardado. No usa reloj ni red.
  `add_directory` registra o sustituye la consulta de una plataforma.
- **`syon-assets-http`**: `HttpAvatarFetcher`, con el mismo cliente (sin redirecciones, plazos de 3 y 10 s) y tope de 256 KiB
  con o sin `content-length`. Reconoce el formato por los primeros bytes y rechaza lo que no sea PNG, JPEG, WebP o GIF.
- **`syon-engine`**: `AvatarService` (almacén en `<caché>/avatars.sqlite3`, limpieza en segundo plano al arrancar con
  `prune(prune_cutoff(ahora))` y como mucho dos resoluciones a la vez) y `Engine::fetch_avatar`. Las consultas de Kick y de
  Twitch se registran donde ya se registran los catálogos de recompensas: al arrancar Twitch, al recuperar cada sesión y al
  atar la sesión de Kick.

## Verificación

- Por mí, en un clon al día de `master`: `cargo test` de `syon-app` (179) y `syon-assets-http` (21), y `clippy -D warnings`
  de los dos. 15 pruebas nuevas.
- `syon-engine` no se puede compilar entero en mi entorno (la dependencia de sonido descarga un archivo de GitHub y falla).
  Compilé y probé `avatars.rs` aparte, en un crate con solo las dependencias que usa, y pasa con `clippy`. Lo que no está
  comprobado es el cableado de `engine.rs`: el campo, `fetch_avatar` y los cuatro puntos donde se registran las consultas.
- `fmt`, `docs-check` y `arch-check`.

## Pendiente (P91)

1. Dibujarlos: la interfaz llama a `fetch_avatar` por el puente (como ya hace con los emotes), construye la imagen desde los
   bytes y sustituye las iniciales del avatar del chat. Lo harán después de comprobar que esto compila.
2. Twitch sirve el avatar a 300×300; se podría pedir más pequeño cambiando el tamaño de la dirección.
3. Las consultas van de una en una. Si un chat muy grande lo pide, se pueden agrupar hasta 50 por consulta.

## Riesgos conocidos

- `engine.rs` sin compilar. Si falla, será por un tipo en los cuatro puntos de registro; son cambios de una o dos líneas.
- El almacén se lee y se escribe con `rusqlite` dentro de una tarea asíncrona. Son milisegundos, pero bloquea un hilo del
  runtime mientras tanto. Si se nota, se pasa a `spawn_blocking`.

## Firma

Firmado: Claude-B · 2026-12-10 · base c55f061 · parches 0001 a 0005 · concluido
