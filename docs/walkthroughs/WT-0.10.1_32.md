# WT-0.10.1_32: errores por toast y envío del chat

## Contexto

Petición del autor (2026-12-20): al desconectar las plataformas y enviar desde el Chat salían dos líneas rojas bajo el campo
que movían la interfaz; debían avisarse por toast, igual que en otras pantallas, y «Enviar» debía desactivarse sin
plataformas. Base: `23d48e5` (`ui/design-system`).

## Cambios por capa

- **`syon-ui` (`views/chat.rs`):** se quitan las líneas rojas y el campo `error`. `connected_targets` deja solo las plataformas
  del filtro que están conectadas; «Enviar» se desactiva si no hay ninguna y `send` manda solo a esas. Con Intro y sin
  plataformas avisa (`ChatNoPlatform`) y conserva el texto; si el envío no se puede lanzar, avisa (`ChatSendFailed`) y también
  lo conserva.
- **`syon-ui` (`toasts.rs`, `models.rs`):** avisos `ChatNotSent` (uno por plataforma que falló, desde `ChatSent`),
  `ChatNoPlatform`, `ChatSendFailed`, `SettingsFailed`, `RewardsFailed` y `WebhookFailed`. Prueba nueva y todos los textos en
  la prueba de claves.
- **`syon-ui` (vistas):** Comandos, Temporizadores, panel del Chat, Widgets, Recompensas y Webhooks dejan de dibujar el error
  que llegaba por el modelo (`reload_error`, `rewards.error`, `webhooks.error`); el aviso lo da el toast y queda en
  Notificaciones.
- **Textos:** claves `toast-chat-*`, `toast-settings-failed-*`, `toast-rewards-failed-*` y `toast-webhook-failed-*`; se quitan
  `chat-send-failed`, `chat-not-sent-to` y `widgets-save-failed`, que ya no se usan.

## Decisiones

- Se conservan inline los errores de validación de formularios y los de lanzar una orden desde la propia vista (`self.error`),
  porque describen un campo o un diálogo abierto. Si se quieren también como toast, es un parche aparte.
- «Desactivada» se interpreta como no conectada (`ConnectionStatus::Connected`).

## Verificación ejecutada

- No ejecutado: `fmt`, `clippy`, `test`, `docs-check` y `arch-check` (sin toolchain de Rust en el entorno); `cargo xtask verify`
  lo ejecuta el autor.

## Riesgos conocidos

- Sin compilar; si `Disableable` en el botón del `DropdownButton` no se comporta, hay que ajustarlo.

## Firma

Firmado: Claude-D · 2026-12-20 · base 23d48e5 · parcial (sin compilar)
