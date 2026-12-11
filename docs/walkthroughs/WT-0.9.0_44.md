# WT-0.9.0_44: webhooks salientes dentro de Ajustes → Conexiones

## Contexto

El autor pidió la interfaz de los webhooks salientes (F8, [diseño 014](../designs/014-webhooks-salientes.md)), no como
pantalla de la barra lateral sino dentro de Conexiones, en la vista de Ajustes, con una captura de ajustes de seguridad
de un CRM como inspiración (tarjetas con etiqueta de estado, interruptor y lista). Base: `bad0b67` (`master`); el autor
trabaja en `ui/design-system`, donde `WT-0.9.0_43` ya estaba ocupado por ADR-0045.

## Cambios por capa

- **`syon-engine`**: `Engine::webhook_store()` da el almacén de `webhooks.toml` como `Arc<dyn WebhookEndpointStore>`, igual
  que `reward_store()`, para que `syon-ui` no nombre el adaptador de TOML. `Engine::send_webhook_test()` envía un evento
  `test` a un destino y devuelve un `WebhookTestReport` (estado, milisegundos y motivo, sin dirección ni secreto). Se
  llama desde un hilo propio, nunca desde una tarea asíncrona.
- **`syon-ui`, reglas** (`webhook_admin`): alta, baja, interruptor y búsqueda de destinos sobre el puerto, con
  `validate_endpoints` de `syon-app` como única regla de validez. Con formato Discord no se firma; con el secreto vacío,
  tampoco.
- **`syon-ui`, modelo y puente**: `WebhooksModel` guarda los destinos como filas sin dirección ni secreto (solo el host),
  el último error de un cambio y el resultado de la última prueba de cada destino. El puente añade `load_webhooks`,
  `add_webhook`, `set_webhook_enabled`, `remove_webhook` y `test_webhook`, que tras cada cambio llaman a
  `reload_webhooks` para aplicarlo en caliente.
- **`syon-ui`, vista**: `views/webhooks.rs` es un panel (`WebhooksPanel`) que cuelga de la página de conexiones de
  `views/settings.rs` con `SettingItem::render`. Cada destino es una tarjeta con nombre, etiquetas de formato, de
  `http`/`https` y de estado, host, origen y eventos, interruptor, «Probar» y «Quitar» (con confirmación). «Añadir
  webhook» abre un diálogo con nombre, dirección, formato, secreto (generado, visible solo ahí), eventos y orígenes.
- **Navegación**: se quita `Destination::Webhooks` de la barra lateral y de los textos; ya no hay pantalla propia.
- **Textos**: `assets/i18n/es/webhooks.ftl` y dos claves nuevas en `settings.ftl`.

## Archivos afectados

`crates/syon-engine/src/{engine,lib,webhooks}.rs`, `crates/syon-ui/src/{bridge,lib,models,router,shell,webhook_admin}.rs`,
`crates/syon-ui/src/views/{mod,settings,webhooks}.rs`, `assets/i18n/es/{nav,settings,webhooks}.ftl`,
`docs/estado.md`.

## Verificación

- Revisión del código y de las firmas de `gpui-kit` contra su fuente, y cruce de todas las claves de `t!` con
  los `.ftl`: ninguna falta ni sobra.
- Pruebas nuevas: seis en `webhook_admin` (alta válida, Discord sin firma, secreto vacío, altas inválidas sin guardar
  nada, nombre repetido, interruptor y baja) y las de `router` ajustadas de nueve a ocho destinos.
- No ejecutado, lo ejecuta el autor: compilación, `cargo fmt`, `clippy -D warnings`, pruebas, `xtask docs-check`,
  `xtask arch-check`, `deny`, `machete` y revisión en pantalla. En el entorno donde se escribió no había `cargo`.

## Limitaciones

- Un destino guardado no se edita: la dirección no se vuelve a mostrar, así que cambiarlo es quitarlo y crearlo de nuevo.
- Las estadísticas de entrega (`Engine::webhook_stats`) no se muestran todavía.
- El panel lee `webhooks.toml` al abrir la aplicación y con «Actualizar»; un cambio a mano no aparece solo.
- La prueba mantiene el bloqueo de lectura del engine hasta que el destino responde o vence el plazo del cliente HTTP.
