# WT-0.10.1_24: pantalla «Temporizadores» (diseño 031, parche 4 del plan)

## Contexto

Sigue a [WT-0.10.1_22](WT-0.10.1_22.md): con las reglas, el almacenamiento y el engine ya aplicados en `ui/design-system`, el
autor pidió continuar con lo pendiente, la pantalla de D7. Base: `af8a6f5`.

## Cambios por capa

- **`syon-ui` (puente)**: `EngineBridge::save_timers`, que guarda y avisa `SettingsReloaded` o `SettingsFailed` como
  `save_commands`, y `EngineBridge::timer_status`, una lectura con `try_read` que no espera al engine.
- **`syon-ui` (destino)**: `Destination::Timers` en el grupo «Contenido», justo después de Comandos, con el icono del reloj.
- **`syon-ui` (lógica pura)**: `timer_edit.rs`, sin GPUI: partir los mensajes por línea, leer enteros, sustituir o añadir en la
  lista, la cuenta atrás y el texto de un error.
- **`syon-ui` (vista)**: `views/timers.rs`. La lista tiene una tarjeta por temporizador con interruptor, estado, mensaje de
  muestra, intervalo y líneas, plataformas y cuánto falta para el próximo envío (se redibuja cada segundo). Hay botón de
  nuevo (desactivado con 10), diálogo de alta y edición (nombre, mensajes uno por línea, minutos, líneas, plataformas y
  activo) y confirmación al quitar. Todo cambio arma la lista completa, la valida con `validate_timers` y se la entrega al engine.
- **Textos**: `assets/i18n/es/timers.ftl` y `nav-timers` en `nav.ftl`.

## Archivos afectados

`crates/syon-ui/src/{bridge.rs,lib.rs,router.rs,shell.rs,timer_edit.rs}`, `crates/syon-ui/src/views/{mod.rs,timers.rs}`,
`assets/i18n/es/{nav.ftl,timers.ftl}`, `docs/estado.md`, `docs/frentes-hechos.md`, `docs/pendientes-hechos.md` y este walkthrough.

## Verificación

- `timer_edit.rs`: 5 pruebas en verde, ejecutadas en un crate aparte que incluye el archivo (no depende de GPUI).
- `cargo fmt --all`: sin cambios pendientes.
- **No se pudo compilar `syon-ui` ni `syon-engine`** en el entorno de la IA (el `build.rs` de `sherpa-onnx-sys` descarga su
  biblioteca y GPUI necesita librerías de escritorio). La vista y el cableado se escribieron copiando los patrones de
  `views/webhooks.rs` y `views/commands.rs`, sin comprobarlos con el compilador, y las pruebas de `router` (ahora con 12
  destinos) tampoco se ejecutaron. Queda como P139.
- `cargo xtask verify`, `deny`, `machete`, `docs-check` y `arch-check`: no ejecutados (`verify` lo ejecuta el autor).

## Riesgos conocidos

- Lo más probable al compilar son diferencias pequeñas de tipos en `views/timers.rs` (`value()` de los campos, `Tag::child` con
  `&'static str`, `Disableable` en `Button`).
- La cuenta atrás se lee del engine por nombre; si se renombra un temporizador, muestra «Se mostrará cuando el temporizador
  empiece a contar» hasta el siguiente ciclo de 5 s.
- Un temporizador con el mismo nombre que otro se rechaza al guardar, con el motivo en rojo sobre la lista o en el diálogo.

## Pendiente

P139 (compilar y probar engine y pantalla) y la categoría de temporizadores del importador (D8), que sigue en P136.

## Firma

Firmado: Claude-C · 2026-12-19 · base af8a6f5 · parches 0001 y 0002 · parcial: sin compilar `syon-ui` ni `syon-engine` (P139)
