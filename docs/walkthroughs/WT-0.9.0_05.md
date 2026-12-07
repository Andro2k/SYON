# WT-0.9.0_05: spike de F9, código y guion de prueba (P69, parches 3 y 4 del plan)

## Contexto

Con `syon ui` abriendo una ventana en Windows ([WT-0.9.0_04](WT-0.9.0_04.md), con la prueba del autor del 2026-12-06), este
trabajo escribe lo que el spike del [diseño 016](../designs/016-interfaz-gpui-kit.md) (sección 6) necesita para juzgar los
criterios 3 a 6 del ADR-0005 **en pantalla**. Aquí no hay pantalla ni GPU, así que el resultado lo da el autor con el guion
de abajo; este documento queda **parcial** hasta entonces. Base: `9cca2bd`.

## Cambios

- `crates/syon-ui/src/spike/mod.rs` (nuevo, temporal): la vista del spike con
  - una **lista virtualizada** (`v_virtual_list` de GPUI Kit) de 10 000 mensajes sintéticos de altura fija, con autores con
    acentos y color, un emoji y «emotes» dibujados como cajas de color (no son imágenes), y botones **Inicio**, **Final** y
    **Ráfaga +1000** (añade mil mensajes y baja al final);
  - un **campo de texto** (`Input` de GPUI Kit) con un botón **Enviar** que vacía el campo y muestra lo enviado;
  - una fila de **iconos Lucide** del paquete con texto con acentos y un emoji;
  - un botón **Abrir overlays en el navegador** (vía D4 a), activo solo si el servidor de overlays arrancó.
- `crates/syon-ui/src/app.rs`: registra los iconos (`with_assets`) y abre el spike en lugar de la vista vacía.
  `README.md` del crate, `AGENTS.md` y el plan del diseño 016 reflejan el cambio.
- **Sin Meslo:** el spike intentó cargarla opcionalmente y, tras la prueba, el autor decidió no usarla por ahora (D8). Se
  quitó la carga y el diseño 016 lo recoge.

## Lo que se vio en Windows (el autor, 2026-12-07)

Con una captura y el registro de `cargo run -p syon ui`:

- La ventana abre con barra de título «SYON». La lista dibuja las filas con color de autor, emotes de color, acentos
  (`Müller`, `niño_gamer`, `¿Alguien más escucha la canción?`) y el emoji; los cinco iconos Lucide, los botones, el
  campo de texto y el botón **Enviar** (con su icono) se ven. **Meslo** no estaba y su línea salió con cuadros: es lo
  esperado sin la fuente y motivó quitarla.
- Al cerrar salen los **mismos ocho errores** «identificador de ventana no válido» que con la ventana vacía
  ([WT-0.9.0_04](WT-0.9.0_04.md)), así que no los causan ni la lista ni el engine. Leyendo el código de `gpui-pre-windows`
  0.3.15, `calculate_window_bounds` pide `GetWindowPlacement` cuando el sistema ya destruyó la ventana y registra el fallo;
  es ruido del propio GPUI al cerrar, sin efecto visible. Es una lectura del código, no una comprobación.
- El aviso de DXGI sobre la depuración de DirectX es de esa máquina (falta la capa de depuración) y no afecta.

Además, el autor informó después de usarlo: **no hay tirones** al desplazar la lista ni con las ráfagas, y **los acentos
funcionan** en el campo de texto.

**No se informó, y queda sin comprobar:** pegar, mover el cursor y seleccionar, deshacer, qué hace **Enviar**, si el botón
de overlays estaba activo y abre el navegador, y el tamaño de la compilación de lanzamiento.

## Guion de lo que falta (Windows)

1. **Criterio 3, texto (resto):** pega un texto largo con Ctrl+V; mueve el cursor con las flechas, Inicio/Fin y
   Ctrl+flechas; selecciona con Shift; deshaz con Ctrl+Z; pulsa **Enviar**. (Lista sin tirones y acentos ya vistos.)
2. **Criterio 5 (vía a):** con los overlays activados en `settings.toml`, el botón debe abrir el navegador en la dirección
   del servidor (la raíz puede responder 404: lo que importa es que llegue). Las vías b y c de D4 no se probaron.
3. **Criterio 6:** `cargo build --release -p syon`; anota el tamaño de `target\release\syon.exe` y el tiempo. Mientras no se
   fije el subsistema de Windows (F10), se abrirá también una consola.

## Estado de los criterios

| # | Criterio | Estado |
| --- | --- | --- |
| 1 | Estabilidad de la API | Cumplido en Linux y en Windows (el autor compiló con 1.100.1); una sola familia de GPUI en Linux ([WT-0.9.0_02](WT-0.9.0_02.md)) |
| 2 | Windows y Linux | Windows: arranca, dibuja y se maneja la lista y el texto con acentos (el autor); falta el resto del paso 1. Ubuntu con X11 y Wayland: sin probar |
| 3 | Lista virtualizada y texto | **Cumplido en lo visto:** sin tirones con 10 000 mensajes y ráfagas, y acentos correctos; falta pegar, cursor, selección y deshacer (paso 1) |
| 4 | Tipografía por defecto e iconos | **Cumplido** en lo visto: iconos Lucide y texto con acentos y emoji sin cuadros; Meslo descartada por el autor |
| 5 | Vista previa de overlays | Solo la vía a (botón); falta la observación (paso 2) |
| 6 | Empaquetado | Falta medir (paso 3); el arranque sin consola es de F10 |

La **puerta de decisión** es del autor (P72): con los criterios críticos (1, 2, 3 y 6) a la vista elige seguir con GPUI
Kit o un respaldo del ADR-0005, antes de las pantallas del parche 6 en adelante.

## Archivos afectados

`crates/syon-ui/src/app.rs`, `crates/syon-ui/src/lib.rs`, `crates/syon-ui/src/spike/mod.rs` (nuevo),
`crates/syon-ui/README.md`, `AGENTS.md`, `docs/estado.md`, `docs/pendientes-hechos.md`, `docs/designs/016-interfaz-gpui-kit.md`
y `docs/walkthroughs/WT-0.9.0_05.md` (nuevo).

## Verificación

Con Rust 1.100.1 en Linux: `cargo fmt --all -- --check`, `cargo clippy -p syon-ui -p syon --all-targets --locked -- -D
warnings`, `cargo xtask arch-check` (17 crates) y `cargo xtask docs-check` pasan. `cargo xtask verify`, `deny` y `machete`
los ejecuta el autor. La ventana la vio el autor (captura y registro, arriba); el rendimiento y el comportamiento del texto no se vieron.

## Riesgos conocidos

- Las filas tienen altura fija y no hay imágenes: los emotes reales (imágenes) y los mensajes que ocupen varias líneas
  quedan sin medir; la lista virtual solo admite alturas conocidas de antemano.
- Los 10 000 mensajes se generan al arrancar y el botón de ráfaga copia el vector si hay otra referencia; es un banco de
  pruebas, no el diseño del modelo.
- Los iconos Lucide del paquete por defecto son 106: no hay «enviar», «música» ni «mensaje», así que la interfaz final
  usará otros dibujos o el catálogo completo (`AllAssets`).

## Firma

Firmado: Claude-B · 2026-12-07 · base d91537d · parches 0001 y 0002 del spike y uno más de observaciones · P69 hecho por lo hecho; lo que falta de ver y la puerta de decisión son P72
