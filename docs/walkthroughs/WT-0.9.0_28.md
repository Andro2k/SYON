# WT-0.9.0_28: icono de plataforma, iconos de rol y hora en el chat

## Contexto

El autor pidió, sobre una captura del chat (P90): el icono de la plataforma junto al nombre, iconos en lugar de los rangos
en letras y la hora de cada mensaje. También preguntó si se pueden guardar los avatares de los usuarios y los emotes, y
en qué formato.

## Cambios por capa

- **`views/chat.rs`**: la cabecera de cada mensaje queda como nombre, icono de la plataforma (con el color de su marca),
  iconos de rol y hora `HH:MM`. Los roles se dibujan como en Twitch: corona (streamer), espada (moderador), gema (VIP) y
  estrella (suscriptor), cada uno con su color; el nombre sale al pasar el ratón. `role_labels` pasa a `role_badges`, y la
  hora la da `clock`, una función pura con prueba.
- **`badge.rs`** (nuevo): `icon_badge`, un icono con tooltip y etiqueta de accesibilidad. Lo usan el chat y la barra de
  estado, que dejó de repetir ese código.
- **`assets.rs`**: `brand` (nombre, icono y color de cada plataforma) sale de `status.rs`, y el origen de recursos suma los
  iconos de rol del catálogo de GPUI Kit.
- **`Cargo.toml` y `Cargo.lock`**: `syon-ui` depende de `jiff`, que el workspace ya usaba (solo una línea en el lock);
  `docs/deps.md` lo anota.

## Decisiones que tomé

- La hora es la local del sistema (`jiff::tz::TimeZone::system`), en 24 horas y sin segundos; es la de recepción en SYON,
  no la que manda la plataforma.
- Los iconos de rol son genéricos (Lucide), no las insignias de cada plataforma: esas son imágenes que hay que pedir a sus
  API y pueden ser distintas por canal.
- La hora va al final de la cabecera, atenuada.

## Pendiente

Los avatares (P91). El mensaje de Kick los trae; el de Twitch no, y hay que pedirlos aparte (la API de usuarios, por
lotes). Se guardarían con el puerto `ImageStore` de [ADR-0042](../adr/0042-imagenes-de-emotes-en-disco.md), en
`images/avatars/<plataforma>/<id>`.

## Verificación

- `cargo fmt --all --check`, `cargo xtask docs-check` y `cargo xtask arch-check`.
- No ejecutado, lo ejecuta el autor: compilación, `clippy -D warnings`, pruebas (nueva: `la_hora_sale_como_hh_mm_en_la_zona_dada`)
  y verlo en pantalla.

Al compilar el autor, `jiff` 1.1.1 no tiene `Timestamp::to_zoned`; el método de esa versión es `to_zoned_datetime`, el que ya
usa el registro del engine. `clock` se comprobó aparte contra `jiff` 1.1.1 con los tres casos de su prueba.

## Riesgos conocidos

- Si un icono de rol sale en blanco, mirar que `Crown`, `Sword`, `Gem` y `Star` estén en `ExtraIcons` de `assets.rs`.
- En Windows, `jiff` saca la zona del sistema con su base de zonas incluida; si la hora saliera en UTC, es lo primero a revisar.

## Firma

Firmado: Claude-B · 2026-12-09 · base e288717 · parches 0001 a 0003 · concluido
