# WT-0.10.1_12: sección de notificaciones con historial de avisos

## Contexto

Los avisos de la esquina (seguidores, suscripciones, canjes, directos, cambios de comandos, actualizaciones…) se cierran
solos y, si no se miran, se pierden. El autor pidió una sección para verlos después, con un botón para quitar cada uno y
otro para vaciarlos todos. Se apoya en el menú de bienvenida (WT-0.10.1_10) y convive con la pantalla de Reportes (WT-0.10.1_11). Base: `c1c8f41` (`ui/design-system`).

## Cambios por capa

- **`syon-ui` (`notification_log.rs`, nuevo):** `NotificationLog`, el historial en memoria (hasta 100 avisos; al llenarse
  descarta el más antiguo; los identificadores no se reutilizan), y `Age`, que redondea cuánto hace que salió cada aviso.
  Lógica pura, con cinco pruebas.
- **`syon-ui` (`toasts.rs`):** `ToastQueue::push` guarda cada aviso también en el historial; recogerlos para mostrarlos
  (`take`) no lo vacía. `log`, `dismiss` y `clear_log` lo exponen. Dos pruebas nuevas.
- **`syon-ui` (`router.rs`, `shell.rs`):** destino `Notifications` en el grupo «Aplicación» de la barra lateral, junto a
  Registro, Reportes y Ajustes.
- **`syon-ui` (`views/notifications.rs`, nuevo):** lista del más nuevo al más antiguo con tono, título, texto y
  antigüedad; «Quitar» en cada fila; «Vaciar todas» en la cabecera (desactivado sin avisos); estado vacío. Se redibuja
  con el modelo, así que un aviso nuevo aparece sin salir de la pantalla.
- **Textos:** `notifications.ftl` (diez claves nuevas) y `nav.ftl` (`nav-notifications`).

## Decisiones

- El historial vive en memoria y se vacía al cerrar SYON. Guardarlo en disco exigiría una tabla nueva en
  `syon-storage-sqlite` y un puerto en el dominio; queda fuera de este cambio.
- No hay contador de no vistos en la barra lateral: la pantalla muestra todo lo guardado.
- «Vaciar todas» no pide confirmación: lo que borra son avisos ya vistos o prescindibles.

## Archivos afectados

`crates/syon-ui/src/{notification_log.rs,toasts.rs,router.rs,shell.rs,lib.rs,views/notifications.rs,views/mod.rs,views/welcome.rs}`,
`assets/i18n/es/{notifications,nav}.ftl` y `docs/`.

## Verificación

- `cargo fmt --all --check`: pasa.
- `clippy`, `cargo check -p syon-ui`, `cargo test -p syon-ui`, `docs-check`, `arch-check`, `deny`, `machete`: no
  ejecutados: los ejecuta el autor (P129).

## Riesgos conocidos

- `syon-ui` no está compilado. Lo primero que puede fallar: `IconName::Bell` (si no existe, usar `Inbox` u otro),
  `theme.success` y `theme.warning` (si no existen, usar `theme.primary` y `theme.danger`).
- `views/welcome.rs` solo cambia en su prueba de pantallas: la bienvenida no ofrece Notificaciones como objetivo.

## Firma

Firmado: Claude-C · 2026-12-18 · base c1c8f41 · parches 0001 y 0002 · parcial: falta compilar `syon-ui` y probarlo (P129)
