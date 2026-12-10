# WT-0.9.0_31: almacén de avatares en SQLite (primera parte de P91)

## Contexto

El autor propuso guardar los avatares de los usuarios en SQLite, con el id del usuario y la plataforma, y pidió seguir sin
trigger para borrar los viejos. Esta es la primera parte: el almacén. Todavía no hay avatares en pantalla.

## Cambios por capa

- **`syon-app`**, `avatar_store.rs` (nuevo): el puerto `AvatarStore` (`load`, `save`, `prune`) y los tipos que lo rodean.
  `AvatarKey` (plataforma e id válido: letras, cifras, guion y guion bajo, hasta 64), `AvatarFormat` (PNG, JPEG, WebP, GIF),
  `StoredAvatar` (dirección de origen, formato, bytes y fecha; rechaza lo vacío y lo que pase de 256 KiB) y los plazos como
  funciones puras: `is_stale` (7 días) y `prune_cutoff` (30 días).
- **`syon-storage-sqlite`**, `avatars.rs` (nuevo): `SqliteAvatarStore` sobre `avatars.sqlite3`, con el mismo patrón que los
  otros almacenes (abre el archivo en cada operación, controla `user_version`, nunca sobrescribe un archivo que no entiende).
  Tabla `avatars` con clave `(platform, user_id)` y la imagen como BLOB. Guardar usa `ON CONFLICT DO UPDATE`, así que el
  usuario nunca tiene dos filas. `prune` borra lo descargado antes del corte. Sin triggers.
- **Documentación**: [ADR-0043](../adr/0043-avatares-de-usuarios-en-sqlite.md) y su fila en el índice.

## Verificación

- Compilado y probado por mí: `cargo test -p syon-app -p syon-storage-sqlite --locked` (166 y 53 pruebas, 13 nuevas),
  `cargo clippy` de los dos con `-D warnings`, `cargo fmt --all --check`, `docs-check` y `arch-check`.
- No ejecutado: el resto del workspace (no se toca nada fuera de estos dos crates ni de la documentación).

## Pendiente (P91)

1. `ChatMessage` lleva `avatar_url: Option<String>`; son 31 sitios que lo construyen. Kick lo rellena con
   `sender.profile_picture` del mensaje; Twitch no lo trae y el adaptador debe pedirlo a su API de usuarios, por lotes.
2. En el engine, un servicio que mire el almacén, descargue si falta o está viejo, compruebe que la dirección sea `https` y de
   un servidor de imágenes de la plataforma, guarde, y limpie con `prune(prune_cutoff(ahora))` al arrancar.
3. La interfaz pide el avatar por el puente, como los emotes, y lo dibuja en lugar de las iniciales.

## Firma

Firmado: Claude-B · 2026-12-09 · base 3264366 · parches 0001 a 0003 · concluido
