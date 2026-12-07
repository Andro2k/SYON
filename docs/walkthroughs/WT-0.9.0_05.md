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
  - una línea con **Meslo Nerd Font** (si el archivo existe; si no, dice dónde ponerlo) y una fila de **iconos Lucide** del
    paquete;
  - un botón **Abrir overlays en el navegador** (vía D4 a), activo solo si el servidor de overlays arrancó.
- `crates/syon-ui/src/app.rs`: registra los iconos (`with_assets`), intenta cargar Meslo y abre el spike en lugar de la vista
  vacía. `README.md` del crate, `AGENTS.md` y el plan del diseño 016 reflejan el cambio.
- **Meslo no se incluye en el repositorio**: su licencia no está verificada (diseño 016, sección 8) y el autor no la ha
  dado por buena. Hasta entonces se carga desde `crates/syon-ui/assets/fonts/MesloLGSNerdFont-Regular.ttf` o desde la
  variable `SYON_UI_FONT`.

## Guion de prueba para el autor (Windows)

1. `cargo run -p syon ui`.
2. **Criterio 3, lista:** desplázate con la rueda y arrastrando la barra por los 10 000 mensajes; pulsa **Final** e
   **Inicio**; pulsa **Ráfaga +1000** unas diez veces. Anota si hay tirones, saltos o retrasos.
3. **Criterio 3, texto:** escribe `canción, año, ñandú, ¿qué?, ÁÉÍÓÚ`; pega un texto largo con Ctrl+V; mueve el cursor con
   las flechas, Inicio/Fin y Ctrl+flechas; selecciona con Shift; deshaz con Ctrl+Z; pulsa **Enviar**. Si tienes teclado
   o método de entrada en otro idioma, pruébalo.
4. **Criterio 4:** descarga Meslo LGS Nerd Font (Regular), déjala en la ruta de arriba y reinicia. La línea «Meslo: …»
   debe mostrar los símbolos; si dice «cargada» pero se ven cuadros, anota el nombre de la familia que muestra el
   sistema (se pide `MesloLGS Nerd Font`). La fila de iconos debe mostrar cinco dibujos.
5. **Criterio 5 (vía a):** con los overlays activados en `settings.toml`, el botón debe abrir el navegador en la dirección
   del servidor (la raíz puede responder 404: lo que importa es que llegue). Las vías b y c de D4 no se probaron.
6. **Criterio 6:** `cargo build --release -p syon`; anota el tamaño de `target\release\syon.exe` y el tiempo. Mientras no se
   fije el subsistema de Windows (F10), se abrirá también una consola.
7. **Cierre:** anota si siguen los ocho «identificador de ventana no válido» al cerrar con el spike.

## Estado de los criterios

| # | Criterio | Estado |
| --- | --- | --- |
| 1 | Estabilidad de la API | Cumplido en Linux y en Windows (el autor compiló con 1.100.1); una sola familia de GPUI en Linux ([WT-0.9.0_02](WT-0.9.0_02.md)) |
| 2 | Windows y Linux | Windows: la ventana abre ([WT-0.9.0_04](WT-0.9.0_04.md)); falta manejarla con el spike. Ubuntu con X11 y Wayland: sin probar |
| 3 | Lista virtualizada y texto | Código listo; **falta la observación del autor** (guion, pasos 2 y 3) |
| 4 | Tipografía e iconos | Código listo; falta la observación (paso 4) y la licencia de Meslo |
| 5 | Vista previa de overlays | Solo la vía a (botón); falta la observación (paso 5) |
| 6 | Empaquetado | Falta medir (paso 6); el arranque sin consola es de F10 |

La **puerta de decisión** es del autor: con los criterios críticos (1, 2, 3 y 6) a la vista elige seguir con GPUI Kit o un
respaldo del ADR-0005, antes de las pantallas del parche 6 en adelante.

## Archivos afectados

`crates/syon-ui/src/app.rs`, `crates/syon-ui/src/lib.rs`, `crates/syon-ui/src/spike/mod.rs` (nuevo),
`crates/syon-ui/README.md`, `AGENTS.md`, `docs/estado.md`, `docs/designs/016-interfaz-gpui-kit.md` y
`docs/walkthroughs/WT-0.9.0_05.md` (nuevo).

## Verificación

Con Rust 1.100.1 en Linux: `cargo fmt --all -- --check`, `cargo clippy -p syon-ui -p syon --all-targets --locked -- -D
warnings`, `cargo xtask arch-check` (17 crates) y `cargo xtask docs-check` pasan. `cargo xtask verify`, `deny` y `machete`
los ejecuta el autor. La ventana, el rendimiento y el comportamiento del texto **no se vieron**: no hay pantalla aquí.

## Riesgos conocidos

- Las filas tienen altura fija y no hay imágenes: los emotes reales (imágenes) y los mensajes que ocupen varias líneas
  quedan sin medir; la lista virtual solo admite alturas conocidas de antemano.
- Los 10 000 mensajes se generan al arrancar y el botón de ráfaga copia el vector si hay otra referencia; es un banco de
  pruebas, no el diseño del modelo.
- Los iconos Lucide del paquete por defecto son 106: no hay «enviar», «música» ni «mensaje», así que la interfaz final
  usará otros dibujos o el catálogo completo (`AllAssets`).
- El nombre de la familia de Meslo (`MesloLGS Nerd Font`) es el habitual del archivo `MesloLGSNerdFont-Regular.ttf`; no se
  pudo comprobar aquí.

## Firma

Firmado: Claude-B · 2026-12-07 · base 9cca2bd · parches 0001 y 0002 · parcial: el código del spike está hecho; faltan la observación del autor y la puerta de decisión (P69)
