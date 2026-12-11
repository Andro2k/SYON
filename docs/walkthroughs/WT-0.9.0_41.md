# WT-0.9.0_41: pantalla de Widgets (parche 11 del diseño 016)

## Contexto

La pantalla de Overlays era un esqueleto. El autor pidió hacerla como la de Recompensas, con el nombre **Widgets**:
mostrar los widgets que existen, un carrusel de varios elementos al inicio con sugerencias y, al abrir uno, otra pantalla
con su configuración y una vista previa. Cubre el parche 11 del plan del [diseño 016](../designs/016-interfaz-gpui-kit.md)
con la vía de D4: vista previa dibujada con componentes nativos y un botón «Abrir en el navegador», sin vista web.

## Cambios por capa

- **`syon-engine`**: `Engine::save_overlay(OverlaySettings)` en `settings_loading.rs`, con las mismas garantías que
  `save_ui` (parte del archivo en disco, no escribe si hay secciones inválidas o si el resultado no sería válido, y
  recarga). Las dos comparten ahora el auxiliar privado `save_edited`. Prueba nueva en su propio binario,
  `tests/engine_overlay_settings.rs`, con el servidor apagado para no ocupar el puerto 8090.
- **`syon-ui`**:
  - `router.rs` y `shell.rs`: `Destination::Overlays` pasa a `Destination::Widgets` («Widgets» en la barra lateral).
  - `bridge.rs`: `EngineBridge::save_overlay`, que avisa `SettingsReloaded` o `SettingsFailed` como los demás guardados.
  - `views/widgets.rs` (nuevo): `WidgetsView` muestra el estado del servidor, el carrusel de sugerencias (`Carousel` con
    elementos de ancho fijo, para que se vean varios a la vez; primero los desactivados y después seis destacados) y la
    cuadrícula de los once widgets. `WidgetDetail` es la segunda pantalla, con el botón para volver, el formulario y la
    vista previa. El formulario incluye activarlo, sus campos propios, el rol mínimo de los comandos y la apariencia
    (comunes a todos), y la dirección para OBS con copiar y abrir en el navegador. La vista previa usa los colores de
    `base.css`, el tema y el tamaño elegidos y datos de ejemplo, y sigue lo que se escribe antes de guardar.
  - Lógica sin GPUI y probada: `suggestions`, `initial_values` y `apply` (formulario → `OverlaySettings`).
  - `assets.rs`: los iconos de los widgets (Megaphone, Flame, Vote, Skull, Trophy, Pin, Users, Clock, Hourglass, Timer y
    Sparkles), que GPUI Kit no incrusta por defecto.
  - Los bots del top de chatters se editan por nombre, separados por comas; los filtrados por id se conservan (`bot_users`).
- **Textos**: `assets/i18n/es/widgets.ftl` (nuevo) y `nav-widgets` en `nav.ftl`.
- README de `syon-ui`.

## Parches

1. `docs(estado)`: tomar el frente y reservar este walkthrough.
2. `feat(engine)`: guardar la sección `[overlay]` desde la interfaz.
3. `feat(ui)`: pantalla de Widgets con sugerencias, configuración y vista previa.
4. `docs(walkthrough)`: este archivo y la fila de `docs/estado.md`.

## Verificación

- `cargo fmt --all --check` en verde, con Rust 1.100.1.
- Los `.ftl` se validaron con un analizador de Fluent, y todas las claves que usa la vista existen.
- No ejecutado, lo ejecuta el autor (a petición suya): compilación, `clippy -D warnings`, las pruebas de `syon-engine`
  (`save_overlay_escribe_los_widgets_conserva_el_resto_y_rechaza_lo_invalido`) y de `syon-ui` (once nuevas en
  `views/widgets.rs`), y mirar la pantalla en una ventana.

## Qué mirar al probarlo

- El carrusel: que se vean varias sugerencias a la vez, que las flechas no se salgan del marco (van en el margen `px_12`)
  y que hacer clic en una abra su configuración sin que el arrastre lo dispare.
- Guardar un widget: «Guardado. Se aplica al reiniciar SYON.» y `settings.toml` con el cambio. Un valor fuera de rango
  (combo de 1, tamaño de 300) debe mostrar el error del engine sin escribir nada.
- Copiar la dirección y pegarla en OBS. «Abrir en el navegador» con el servidor en marcha.

## Riesgos conocidos

- Escrito sin compilar: las API de GPUI Kit (`Carousel`, `InputState::step/min/max`, `Tag::warning`, `line_clamp`) se
  comprobaron leyendo el código de `gpui-component 0.13.0` y `gpui-pre 0.3.16`, pero puede quedar algún error de préstamo
  o de tipos.
- Lo guardado no se aplica en caliente: `reload_settings` no reinicia el servidor de overlays ni el servicio de widgets.
  Aplicarlo al momento sería otro cambio del engine (`engine.rs`, hoy de P71).
- La vista previa es una aproximación: la explosión dibuja iconos en lugar de emotes y el reloj solo se actualiza al
  redibujar.

## Firma

Firmado: Claude-B · 2026-12-11 · base f77078b (rama `ui/design-system`) · parches 0001 a 0004 · concluido
