# WT-0.9.0_26: avisos al conectar una plataforma y al cambiar comandos y recompensas

## Contexto

Tras [WT-0.9.0_24](WT-0.9.0_24.md) (avisos de los eventos del canal arriba a la derecha), el autor pidió lo mismo
cuando se conecta una plataforma y cuando se edita, elimina, activa o desactiva un comando o una recompensa (P88).

## Cambios por capa

Solo `syon-ui` y los textos; no se tocó `views/` ni `syon-engine`:

- **`toasts.rs`**: nuevas variantes `PlatformConnected`, `CommandChanged` y `RewardChanged`; el enum `Change`
  (creado, editado, eliminado, activado, desactivado) con su tono; el tono nuevo `ToastLevel::Warning` para los
  borrados; `ToastQueue::push_all`; y dos funciones puras, `command_changes` y `mapping_changes`, que comparan la
  lista de antes con la de después.
- **`models.rs`**: `UiState::apply` llama a esas comparaciones en tres mensajes: `Connections` (una plataforma pasa a
  conectada), `SettingsReloaded` (comandos) y `RewardMappings` (asociaciones). Solo toca esas tres ramas.
- **`shell.rs`**: una línea, el tono `Warning` se traduce a `NotificationType::Warning`.
- **`assets/i18n/es/notifications.ftl`**: los textos nuevos. README de `syon-ui`.

## Decisiones que tomé

- **Se compara estado, no se avisa desde cada vista.** Los comandos se guardan con `save_commands`, que responde con
  `SettingsReloaded`, y las asociaciones con `RewardMappings`. Compararlo en el modelo evita repartir avisos por la
  pantalla de comandos, la de recompensas y el diálogo, y cubre también una recarga manual de `settings.toml`.
- **Activar y desactivar** es un cambio donde solo se invierte `enabled`; si cambia además otra cosa, es una edición.
- **Las recompensas no se activan ni se desactivan**: una asociación solo existe o no (`RewardMapping` no tiene
  `enabled`; el `enabled` que se ve en la pantalla es el de la recompensa de la plataforma, que SYON no cambia). Por
  eso sus avisos son «creada», «editada» y «eliminada».
- **Crear** también avisa, aunque no se pidió: si no, dar de alta un comando se quedaría callado mientras se avisa de
  todo lo demás. Renombrar un comando se ve como eliminar el viejo y crear el nuevo.
- La primera lectura de las asociaciones (de «sin leer» a «leídas») y volver a recibir `Conectado` no avisan. No se
  avisa de las desconexiones: no se pidió.
- Los borrados salen en tono de advertencia (naranja); crear y activar, en éxito; editar y desactivar, en información.

## Verificación

- No ejecutado: **este entorno no tiene el toolchain de Rust**, así que no se corrió `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`,
  `cargo xtask docs-check`, `cargo xtask arch-check`, `cargo deny check` ni `cargo machete`. Lo ejecuta el autor
  (`cargo xtask verify`).
- Comprobado a mano: que todas las claves `toast-*` usadas en `toasts.rs` existen en `notifications.ftl` y que no
  sobra ninguna; que los enlaces de los documentos existen; que las líneas de código nuevas caben en 100 columnas.
- Pruebas nuevas, sin ejecutar: 6 en `toasts.rs` (comandos nuevos, editados y eliminados; activar y desactivar; sin
  cambios; asociaciones; el mismo título en otra plataforma; tonos) y 3 en `models.rs` (conexión, recarga de ajustes y
  primera lectura de asociaciones). La prueba que valida que cada aviso tiene título y texto se amplió con los tipos
  nuevos.

## Riesgos conocidos

- Al no haber compilado, puede haber errores de tipos o ajustes de `rustfmt` (por ejemplo, el brazo de `level` que
  junta `CommandChanged` y `RewardChanged`).
- Una recarga de `settings.toml` que cambie muchos comandos a la vez deja como máximo 8 avisos (los más recientes).
- Si el motor reenvía los ajustes con los comandos reordenados, no hay aviso: se comparan por nombre, no por posición.

## Firma

Firmado: Claude-sin-etiqueta · 2026-12-09 · base bbb415a · parches 0001 a 0003 · concluido
