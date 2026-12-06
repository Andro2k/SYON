# WT-0.9.0_02: aceptación del diseño 016 y del ADR-0036 (P61) y primer resultado del spike de F9 (P62)

## Contexto

El autor aceptó el 2026-12-06 el [diseño 016](../designs/016-interfaz-gpui-kit.md) y el
[ADR-0036](../adr/0036-gpui-kit-para-la-interfaz.md) y decidió D1 a D9 **según la recomendación del diseño**. Pidió
además que el plan de F9 incluya en su orden lo que las fases anteriores dejaron a la interfaz (P11, P38 y el filtro del
chat) y que, si mientras tanto se aplican parches de F7 o F8, se haga `git fetch` y `git rebase origin/master` antes de
exportar. `origin/master` no se movió durante este trabajo (base `2395f54`).

Este cambio **no toca ningún crate ni `Cargo.toml`**. El plan de parches exige que el parche 2 (el crate `syon-ui` con
`gpui-kit`) deje `cargo xtask verify` en verde, y con el toolchain del repositorio no puede (ver el resultado del spike).
Subir el toolchain lo decide el autor (D9, P64), así que el spike se detiene en esa puerta, antes de escribir código.

## Cambios

**Documentación**

- Diseño 016 y ADR-0036 pasan a «Aceptado» y «Aceptada (a validar con el spike de F9)», con sus índices, el roadmap y la
  fila de la interfaz de la paridad al día. La sección 11 del diseño recoge D1 a D9 tal como quedaron.
- **D9** no traía recomendación explícita en el diseño. Se tomó lo que dice el plan (parche 2): si hace falta subir el
  toolchain, va en un parche aparte y el autor confirma la versión. Se anota para que el autor lo corrija si pensaba otra
  cosa.
- El plan de parches nombra lo diferido a la interfaz: filtro del chat por plataforma (parche 6), P11 (7) y P38 (9b, con su
  ADR), y pide el rebase antes de exportar.
- Pendientes: P61 pasa a «Hecho»; P62 queda «Pausado (Claude-B)»; nuevos P64 (toolchain, del autor) y P65 (parches 5 a 13).

## Resultado del spike hasta ahora (criterio 1 del ADR-0005)

Entorno: Ubuntu 24.04 con una sola CPU, sin pantalla ni GPU. Se probó un crate de prueba **fuera del repositorio** que solo
depende de `gpui-kit =0.12.0` con sus funciones por defecto y `cargo check`.

| Toolchain | Resultado en Linux |
| --- | --- |
| `1.91.1` (el del repositorio) | No resuelve: `oo7` 0.6.0 (entra por `gpui-pre-linux`, solo en Linux) declara `rustc 1.92` y `gpui-pre-linux` pide `^0.6`, así que no hay versión a la que bajar. Ignorando esa comprobación (`--ignore-rust-version`) tampoco compila: `gpui-pre-util` 0.3.15 usa `slice::as_array`, que es inestable en esa versión |
| `1.93.1` | No compila: `gpui-pre-macros` 0.3.15 usa `str::trim_prefix`, aún inestable |
| `1.100.1` | `cargo check` termina bien (659 paquetes normales en Linux; 4 min 27 s con una CPU) |

- La fuente consultada dice que `str::trim_prefix` se estabilizó en Rust 1.100 (publicada el 2026-11-12); no se probó cada
  versión intermedia, así que **el mínimo exacto está por determinar entre 1.94 y 1.100**: solo consta que 1.93.1 falla y
  1.100.1 funciona.
- Una sola familia de GPUI en el árbol de Linux (`gpui-pre` 0.3.15); `gpui-fast` no entra con las funciones por defecto.
  Hay otros duplicados menores (por ejemplo `bitflags` 1 y 2) que `cargo deny` avisará como `warn`.
- Licencias del árbol (leídas de `cargo metadata`, no de `cargo deny`, que no se pudo instalar aquí): casi todo es
  MIT o Apache-2.0. Fuera de la lista de `deny.toml`, `0BSD` (`enum-iterator`) y `BSL-1.0` (`xxhash-rust`), ambas
  permisivas. Habría que permitirlas en un parche aparte, que decide el autor.
- Rust 1.100.1 se instaló aquí con `micromamba` (conda-forge) solo para esta medición; el repositorio sigue en `1.91.1`.

## No ejecutado

- Criterios 2 (Windows y Linux con ventana), 3 (lista virtualizada con 10 000 mensajes y campo de texto), 4 (Meslo e
  iconos), 5 (vista previa) y 6 (empaquetado): piden pantalla y, para Windows, el equipo del autor. No se escribió código
  de `syon-ui`.
- Compilar con `1.100.1` en Windows, `cargo tree -d` completo con el crate real y la lectura de los cambios entre `gpui-kit`
  0.9 y 0.12.
- `cargo xtask verify`, `fmt`, `clippy`, `test`, `deny` y `machete`: el cambio no toca código ni dependencias.

## Archivos afectados

`docs/estado.md`, `docs/designs/016-interfaz-gpui-kit.md`, `docs/designs/README.md`, `docs/adr/0036-gpui-kit-para-la-interfaz.md`,
`docs/adr/README.md`, `docs/roadmap.md`, `docs/requirements/paridad.md` y `docs/walkthroughs/WT-0.9.0_02.md` (nuevo).

## Verificación

- `cargo xtask docs-check`: sin problemas. `cargo xtask arch-check`: sin problemas (16 crates). Ambos sobre un clon limpio de
  `origin/master` (`2395f54`) con los tres parches aplicados con `git am` sin `-3`.

## Riesgos conocidos

- Subir el toolchain de `1.91.1` a 1.100 o más toca toda la CI, `cargo-deny`, `cargo-machete` y el resto de crates (la
  edición 2024 y los avisos nuevos de `clippy` pueden pedir correcciones). Conviene medir ese cambio antes de decidir (P64).
- El mínimo de Rust de `gpui-kit` subirá con cada versión; fijar `=0.12.0` evita sorpresas, pero no un toolchain viejo.
- Lo de Windows está sin comprobar: `oo7` solo entra en Linux, y puede que Windows tenga otros mínimos.

## Firma

Firmado: Claude-B · 2026-12-06 · base 2395f54 · parches 0001 a 0003 · parcial: el spike (P62) queda pausado en la puerta del toolchain, anotado en P62 y P64 de `docs/estado.md`
