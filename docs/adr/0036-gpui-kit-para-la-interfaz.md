# ADR-0036: Interfaz: GPUI Kit como distribución de GPUI

- Estado: Aceptada (a validar con el spike de F9)
- Fecha: 2026-12-06

## Contexto

El [ADR-0005](0005-ui-gpui-directo.md) eligió GPUI «directamente desde Rust» para la interfaz de F9 y dejó dos riesgos
abiertos: GPUI se publica en varias distribuciones independientes del mismo código (`gpui-pre`, `gpui-box`,
`bezel-gpui`) que no se pueden mezclar, y un framework sin componentes obliga a escribir a mano botones, listas,
campos de texto, temas y diálogos. El autor pidió el 2026-12-06 planificar F9 con **GPUI Kit**.

GPUI Kit (`gpui-kit`, de Longbridge, licencia Apache-2.0, edición 2024) es el crate paraguas que una aplicación declara
como única dependencia. Lo que se comprobó el 2026-12-06 en crates.io y en el código de la versión 0.12.0:

- Reúne `gpui-base` (comportamiento y estado sin estilo) y `gpui-component` (sistema de interfaz con estilo), más un
  paquete de iconos Lucide (`gpui-kit-assets`). Sus funciones por defecto son `gpui-pre`, `component`, `assets`, `x11` y
  `web-threads`.
- Fija el GPUI que le corresponde con una versión exacta (`gpui` y `gpui_macros` `=0.3.15`, de la familia `gpui-pre`), de
  modo que la aplicación no elige ni mezcla distribuciones.
- `gpui-component` trae, entre otros, lista virtual, campos de texto, tablas, barra lateral, ajustes, diálogos,
  notificaciones, barra de título, temas claro y oscuro con tipografías de sistema y `rust-i18n`.
- Es una versión anterior a la 1.0 y publica con frecuencia (de la 0.6 a la 0.12 en pocos meses; su arranque mínimo
  cambió entre la 0.6 y la 0.9). No declara `rust-version`, así que su versión mínima de Rust no consta y hay que
  comprobarla con el toolchain del repositorio (`1.100.1`, desde P64).
- Su destino principal es el escritorio. No trae una vista web: muestra Markdown y HTML con sus propios componentes.

## Decisión

La interfaz de SYON usará GPUI **a través de `gpui-kit`**, fijado exacto (`=0.12.0`, regla de «crate joven» de
`AGENTS.md`), en un crate nuevo `syon-ui`. Es una concreción del ADR-0005, no una contradicción: sigue siendo GPUI, con
un solo conjunto de versiones. El autor la aceptó el 2026-12-06. La decisión **no es definitiva** hasta que el spike de F9 cumpla los seis criterios del
ADR-0005 (diseño [016](../designs/016-interfaz-gpui-kit.md)); si falla alguno de los críticos, el autor elige entre los
respaldos del ADR-0005.

## Alternativas consideradas

- **GPUI directo (`gpui-pre`) sin Kit**: es lo que decía el ADR-0005. Obliga a escribir toda la biblioteca de
  componentes y a fijar a mano la distribución; no hay ganancia que lo compense salvo menos dependencias.
- **`gpui-base` sin `gpui-component`**: aprovecha el comportamiento (foco, lista virtual, entradas) y deja el estilo a
  SYON. Queda como opción si el aspecto de `gpui-component` no sirve; se decide en el diseño 016 (D2).
- **Otras bibliotecas sobre GPUI** (`gpuikit`, `GPUIX`): `GPUIX` ya se descartó en el ADR-0005 por añadir Node o Bun;
  las demás tienen menos recorrido y otra licencia o API. No se evaluaron más.
- **Tauri, Slint, iced, egui y Qt vía `cxx-qt`**: respaldos del ADR-0005 si el spike no valida GPUI.

## Consecuencias

- Una dependencia directa nueva con un árbol grande: el parche que la añade lleva su fila en `docs/deps.md`, la
  medición de `cargo deny` (licencias, duplicados y avisos) y la de tiempo y tamaño de compilación. `deny.toml` ya admite
  Apache-2.0; cualquier otra licencia que aparezca se decide con datos, no por adelantado. Apache-2.0 es compatible con
  la GPL-3.0-or-later de SYON ([ADR-0033](0033-licencia-gpl-3-0-or-later.md)); no es asesoría legal.
- Cada subida de `gpui-kit` puede romper la compilación. Se sube a mano, una versión cada vez, y con el spike como
  prueba de humo.
- El toolchain de `rust-toolchain.toml` era `1.91.1` y se quedaba corto: el spike midió en Linux que `gpui-kit =0.12.0` no
  compila con él y sí con `1.100.1` ([WT-0.9.0_02](../walkthroughs/WT-0.9.0_02.md)). El autor lo subió a `1.100.1` el 2026-12-06 (P64), lo que
  afecta a toda la CI.
- La CI de Ubuntu necesitará paquetes de sistema para GPUI (ventanas, teclado y gráficos); la lista exacta se fija en el
  spike.
- `arch-check` ya reconoce `syon-ui` como interfaz (depende de `syon-engine` y `syon-app`, y `syon` depende de él); no
  hay que tocar `xtask`.
- Sigue sin resolverse la vista previa de overlays dentro de la aplicación: el diseño 016 (D4) propone cómo.
