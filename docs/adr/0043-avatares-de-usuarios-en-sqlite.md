# ADR-0043: Avatares de los usuarios del chat en `avatars.sqlite3`

- Estado: Aceptada (pedida por el autor)
- Fecha: 2026-12-09

## Contexto

El chat dibuja a cada autor con sus iniciales. El autor quiere su avatar. Los emotes ya se guardan como archivos
([ADR-0042](0042-imagenes-de-emotes-en-disco.md)), pero un avatar es distinto: se identifica por usuario y no por
imagen compartida, cambia con el tiempo y hace falta saber cuándo se bajó para renovarlo o descartarlo. SYON ya tiene
almacenes SQLite ([ADR-0023](0023-almacen-sqlite-para-recompensas.md)), así que no entra ninguna dependencia nueva.

## Decisión

1. **Un archivo `avatars.sqlite3` en la carpeta de caché** (`~/.SYON/cache`, [ADR-0020](0020-carpeta-personal-punto-syon.md)):
   son datos regenerables y borrarlo solo obliga a volver a bajarlos.
2. **La imagen va dentro de la base**, como BLOB, tal como la sirve la plataforma (PNG, JPEG, WebP o GIF) y con su
   formato anotado. No se recodifica.
3. **Una fila por `(plataforma, id de usuario)`**, con la dirección de origen, el formato, la imagen y la fecha de
   descarga. Guardar de nuevo al mismo usuario sustituye la fila (`INSERT ... ON CONFLICT DO UPDATE`), así que su avatar
   viejo no se acumula.
4. **El puerto es `AvatarStore`** en `syon-app` (`load`, `save` y `prune`) y el adaptador `SqliteAvatarStore` está en
   `syon-storage-sqlite`. Como los demás almacenes, abre el archivo en cada operación y no guarda conexión.
5. **Sin trigger.** La limpieza es una operación explícita, `prune(corte)`, que borra lo descargado antes del corte. Se
   prueba con una hora falsa y no hay lógica escondida en la base. Un trigger de `INSERT` tampoco se dispararía cuando
   el guardado reemplaza una fila existente.
6. **Plazos**: un avatar con 7 días o más se renueva; uno con 30 días o más se borra. Un usuario activo se renueva
   cada semana y no llega a los 30; uno que no vuelve desaparece solo.
7. **Tope de 1 MiB por imagen** (256 KiB hasta 0.11.1: las fotos grandes se descartaban). Un avatar de 64 a 70 px pesa pocos kilobytes; lo que pase del tope no se guarda.

## Alternativas

| Alternativa | Por qué no |
|-------------|------------|
| Archivos sueltos como los emotes | Para borrar los viejos habría que llevar un índice aparte, y un trigger no borra archivos. |
| Trigger de limpieza | Solo reacciona a cambios de la tabla, no al paso del tiempo, y no cubre el reemplazo de una fila. |
| Guardar solo la dirección | La plataforma puede cambiarla o retirarla, y cada arranque volvería a descargar todo. |

## Consecuencias

- La interfaz recibirá bytes y no una ruta, así que construirá la imagen desde memoria.
- Quedan para las partes siguientes: que `ChatMessage` lleve la dirección del avatar (Kick la trae en el mensaje; en Twitch
  hay que pedirla a su API de usuarios, por lotes), la descarga y la renovación en el engine, y dibujarlo en el chat.
- La dirección que se descargue saldrá de la respuesta de la plataforma y no del texto de un espectador; el engine
  comprobará que sea `https` y de un servidor de imágenes de la plataforma antes de pedirla.
