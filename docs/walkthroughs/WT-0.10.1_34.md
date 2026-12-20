
# WT-0.10.1_34: la importación de MiniKick pasa a un diálogo

## Contexto

La vista previa de «Importar de MiniKick» se desplegaba dentro de Ajustes y ocupaba casi dos pantallas, con «Importar» al final.
El autor pidió el 2026-12-20 pasarla a un diálogo y aprobó la propuesta: un botón en Ajustes, un diálogo con el cuerpo
desplazable y el pie fijo, secciones informativas plegables y el resultado en el mismo diálogo. Base: `88bd7a0` de
`ui/design-system`. Cambia solo la interfaz: el caso de uso, `ImportAccess` y `import_edit.rs` quedan como estaban.

## Cambios por capa

- **`syon-ui` (`views/settings.rs`):** el grupo «Importar de MiniKick» tiene una sola fila con el botón «Elegir respaldo…», que
  llama a `ImportPanel::pick`. Ya no incrusta el panel.
- **`syon-ui` (`views/import.rs`):** `ImportPanel` es el contenido del diálogo. `pick` abre el selector de archivos, `read` lee
  y cuenta en segundo plano y, si se puede leer, abre el diálogo (640 px) con `window.open_dialog`; si no, avisa y no abre nada.
  El cuerpo se desplaza a partir de 420 px y el pie queda fuera del desplazamiento: «Cancelar» e «Importar» en la vista
  previa y «Cerrar» en el resultado. «Del respaldo no entran» y «No se importa» van plegadas y «Avisos» abierta; cada título
  lleva cuántas líneas trae. El aviso de que no se pudieron aplicar los cambios al momento queda dentro del resultado. Se
  quitan el campo `notice`, `reset` y el botón «Importar otro respaldo»: para otro respaldo se vuelve a pulsar el botón.
- **`syon-ui` (`toasts.rs`):** aviso nuevo `Toast::ImportFailed` (tono de advertencia) para los fallos de lectura, de recuento
  y de aplicación, con su caso en la prueba de títulos y mensajes. `ImportPanel` recibe `state` para dejarlo con `push_toast`.
- **`assets/i18n/es`:** `import.ftl` gana `import-item-title`, `import-item-description`, `import-dialog-title` e `import-close` y
  pierde `import-another`; `notifications.ftl` gana `toast-import-failed-title` y `toast-import-failed-message`.
- **`docs/designs/030-…`:** nota de actualización en D1.

## Archivos afectados

`crates/syon-ui/src/views/import.rs`, `crates/syon-ui/src/views/settings.rs`, `crates/syon-ui/src/toasts.rs`,
`assets/i18n/es/import.ftl`, `assets/i18n/es/notifications.ftl`, `docs/designs/030-importar-configuracion-de-minikick.md` y este
walkthrough.

## Verificación

Solo revisión del diff y de las firmas de GPUI usadas (`spawn_in`, `update_in`, `entity`, `open_dialog`, `close_dialog`,
`background_executor` en `AsyncWindowContext`). **No se ejecutó** `cargo fmt --check`, `clippy`, `cargo test -p syon-ui` ni
`cargo xtask docs-check`: el entorno de la IA no tiene Rust. Falta que el autor compile y compruebe en Windows con un respaldo
real: que el botón abre el selector, que el diálogo se ve bien (cuerpo desplazable, pie fijo y secciones plegables), que
«Importar» aplica y muestra el resultado, que «Cerrar» y la X cierran, y que un archivo que no es un respaldo da el aviso.

## Pendiente

La fila para `docs/estado.md` la integra quien coordina (propuesta en el mensaje de entrega).

## Firma

Firmado: Claude-C · 2026-12-20 · base 88bd7a0 · parches 0001 y 0002 · completo
