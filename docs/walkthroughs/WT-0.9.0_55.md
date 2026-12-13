# WT-0.9.0_55 — Dashboard con rejilla reordenable y gráfica de actividad

## Contexto

El autor pidió mejorar el panel de inicio en `ui/design-system`, con una captura de referencia
(tarjetas con cabecera y cuerpo interior), gráficas y el `GridLayout` de GPUI Kit con asa de arrastre.
Base: `0255b48`.

## Cambios

- `syon-ui/src/views/dashboard.rs`: cinco widgets (resumen, mensajes por minuto, plataformas, quién
  más escribe y comandos) en `grid_layout` sobre 12 columnas. Se arrastran por la cabecera y se
  redimensionan desde la esquina. Botón para restablecer la disposición y una columna por debajo de 960 px.
- `syon-ui/src/models.rs`: `SessionStats` cuenta mensajes por minuto y plataforma (últimos 30) y
  `activity()` rellena los minutos sin chat. Prueba nueva.
- `syon-ui/src/assets.rs`: iconos `GripVertical`, `Activity`, `ChartPie`, `Plug` y `Terminal`.
- `assets/i18n/es/dashboard.ftl`: cinco textos.

## Límites

- La disposición se conserva mientras la aplicación está abierta; guardarla en `settings.toml` pide
  cambios en `syon-app` y `syon-storage-toml`.
- El eje de la gráfica termina en el minuto del último mensaje, no en la hora actual.

## Verificación

Solo `cargo fmt --all --check`. **No se compiló ni se ejecutaron pruebas**: quedan a cargo del autor.
