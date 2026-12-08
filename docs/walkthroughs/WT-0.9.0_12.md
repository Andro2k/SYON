# WT-0.9.0_12 — Chat con `Message` y aviso al cerrar la ventana

Agente: Claude-D. Estado: **sin compilar ni probar** (lo verifica el autor).

## Contexto

A petición del autor: usar el [AlertDialog con icono](https://gpui-kit.com/component/alert-dialog/#alertdialog-with-icon) de GPUI Kit al
cerrar la aplicación, y el chat con el componente [Message](https://gpui-kit.com/component/message/#avatar) (avatar, cabecera, contenido y pie).

## Cambios

- **Aviso al cerrar** (`app.rs`): `window.on_window_should_close` abre un `AlertDialog` con icono de advertencia, «Salir» (peligro) y «Quedarme», y
  devuelve `false`; solo «Salir» llama a `remove_window`. Si ya hay un aviso abierto no apila otro. `open_window` ya monta el `Root` con la capa de
  diálogos, así que no hace falta nada más.
- **Chat** (`views/chat.rs`): `MessageScroller` con una `Message` por línea (avatar, cabecera con autor coloreado, plataforma y roles, burbuja con el
  texto, pie «La plataforma borró este mensaje»); los mensajes de la cuenta propia van a la derecha. Filtro Todas/Kick/Twitch, campo de texto con
  Enter y botón Enviar a las plataformas del filtro, y los fallos de envío bajo el campo.
- **Modelo** (`models.rs`): `ChatModel::visible_at` y `evicted_visible`, con pruebas, para mantener las filas del scroller al día sin reiniciarlo
  (así no se pierde la posición de quien sube a leer).
- **Spike** (`spike/`) quitado: el chat real lo sustituye; `Wiring` pierde `overlay_url`.

## Verificación

No ejecuté `cargo check`, `clippy` ni pruebas de `syon-ui`. Las funciones puras de `views/chat.rs` y las del modelo traen pruebas sin GPUI.

## Riesgos

- Puede haber errores de compilación: usé la API de gpui-kit 0.12.0 leída de su documentación y su código, sin compilar.
- Los textos van en español literal; P77 (i18n) deberá pasarlos a `t!()`.
- P72 pedía mirar en Windows pegar, mover el cursor, etc. en el campo del spike: ahora se mira en el campo del chat.
- Sin emotes como imagen (P38) ni hora en el mensaje.
