# WT-0.9.0_24: avisos de eventos arriba a la derecha

## Contexto

El autor pidió que, cuando ocurra un evento, se muestre una notificación en la esquina superior derecha de la ventana
(P86). GPUI Kit ya trae el componente `Notification` (en `gpui-component 0.12.0`) con esa esquina como posición por
defecto, cierre automático y apilado, y `open_window` ya envuelve la vista en `Root`, que dibuja la capa de
notificaciones. Lo que faltaba era decidir qué eventos avisan, con qué texto, y conectarlo a la ventana sin que los
modelos conozcan a GPUI.

## Cambios por capa

Solo `syon-ui` y los textos:

- **`toasts.rs` (nuevo, lógica pura)**: `Toast` (seguidor, suscripción, regalo, canje, directo iniciado y terminado),
  `Toast::from_event`, su tono (`ToastLevel`) y su título y texto, resueltos al mostrarlos y no al crearlos (ADR-0040).
  `ToastQueue` es una cola de 8 que descarta el aviso más antiguo si la ventana tarda: una raid con cientos de
  seguidores no llena la pantalla. El chat no avisa.
- **`models.rs`**: `UiState` lleva la cola (`toasts`). `apply_event` aplica el evento al chat y, si merece un aviso, lo
  deja en la cola y devuelve `true`, para que la ventana se entere por el redibujado. La prueba que usaba `StreamEnded`
  como «evento que no cambia nada» usa ahora `PollDeleted`, porque `StreamEnded` ahora avisa.
- **`shell.rs`**: el armazón observa `UiState` (`observe_in`), recoge los avisos y llama a `push_notification` con una
  `Notification` del tono correspondiente. Lo hace el armazón y no una vista para que el aviso salga con cualquier
  pantalla abierta.
- **`assets/i18n/es/notifications.ftl` (nuevo)**: los textos, con plurales de Fluent para los meses y los regalos.
- `lib.rs` y el README de `syon-ui`.

## Decisiones que tomé

- Avisan: seguidor, suscripción o renovación, suscripciones regaladas, canje de recompensa, y directo iniciado o
  terminado. No avisan el chat, los bans, las encuestas, los mensajes fijados ni el total de seguidores; el autor puede
  ampliar la lista en `Toast::from_event`.
- Tono: seguidor y fin del directo en «info»; suscripción, regalo, canje e inicio del directo en «éxito».
- Posición, anchura, margen y duración (5 s) son los de GPUI Kit por defecto; no se tocó el tema.
- Sin ajuste para silenciarlos y sin acción al hacer clic: no se pidió (YAGNI).

## Verificación

- No ejecutado: **este entorno no tiene el toolchain de Rust** (no hay `cargo` y `static.rust-lang.org` no está entre los
  dominios permitidos), así que no se ejecutó nada de compilación: ni `cargo fmt --all --check`, ni
  `cargo clippy -p syon-ui --all-targets --locked -- -D warnings`, ni `cargo test -p syon-ui --locked`, ni
  `cargo xtask docs-check` ni `arch-check`. Las API de `Notification`, `WindowExt::push_notification` y `observe_in` se
  comprobaron leyendo `gpui-component 0.12.0` y `gpui-kit 0.12.0`, no compilando. No se ejecutó `cargo xtask verify`,
  que lo ejecuta el autor.
- Pruebas nuevas, sin ejecutar: 7 en `toasts.rs` (conversión de cada evento, título vacío del directo, el chat no
  avisa, todos los avisos tienen título y texto en el idioma activo —una clave que falta se devuelve a sí misma—, el
  texto lleva el nombre y la plataforma, orden y vaciado de la cola, descarte del más antiguo) y 1 en `models.rs`.
- Se comprobó a mano que las líneas de código nuevas caben en 100 columnas.

## Riesgos conocidos

- Al no haber compilado, puede haber errores de tipos o avisos de `clippy` en `toasts.rs` y `shell.rs`; lo más probable
  es un ajuste de formato de `rustfmt`.
- Cada aviso nuevo redibuja los modelos (devuelve `true`); es poco frecuente y no pesa.
- Si la ráfaga supera la cola, se pierden los avisos más antiguos sin dejar rastro en el registro.
- El margen superior por defecto de GPUI Kit cuenta una barra de título; con la barra de estado propia puede quedar algo
  separado del borde. Mirar cómo se ve en pantalla.

## Firma

Firmado: Claude-sin-etiqueta · 2026-12-09 · base 5fef966 · parches 0001 a 0004 · concluido
