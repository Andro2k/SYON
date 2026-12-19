# WT-0.10.1_23: cierre de los pendientes que el autor probó el 2026-12-19

## Contexto

El autor indicó el 2026-12-19 que ya concluyó nueve pendientes a su nombre: P117 (aviso al abrir e interruptor de
«Buscar actualizaciones al abrir»), P118 (sesión de Kick revocada al desconectar), P122 (instalador al actualizar a mano),
P124 («Acerca de»), P128 (pantalla de Reportes), P129 (notificaciones), P130 (`cargo xtask verify --notify` en Windows),
P132 (envío real de reportes) y P133 (secretos de minisign y release real). Además, `docs-check` fallaba porque dos
pendientes distintos se abrieron como P134. Base: `526c2d0` de `ui/design-system`.

## Cambios por capa

- **`docs/estado.md`:** salen de «Pendientes por tomar» las 9 filas. Las filas de los frentes de P128, P130, P132 y P133
  dejan de decir «falta probar».
- **`docs/pendientes-hechos.md`:** las 9 filas entran en «Cerrado», de la de Id más alto a la más bajo, con «Confirmado por
  el autor el 2026-12-19»; en P122, P124, P128 y P132 se quitó la frase «sin compilar / no se compiló», que ya no es cierta.
  El P134 de «Reportar» (compilar y probar el botón del Registro) pasa a **P138**; el P134 de aceptar el diseño 030 conserva
  su Id.
- **`docs/frentes-hechos.md`:** pasa la fila cerrada más antigua, porque la tabla de frentes superaría las 10 filas
  «Cerrado» (regla 11 de `AGENTS.md`).

## Parches

`0001` reserva el frente y los nueve pendientes, `0002` renumera el P134 repetido y `0003` es este cierre.

## Archivos afectados

`docs/estado.md`, `docs/pendientes-hechos.md`, `docs/frentes-hechos.md` y este walkthrough.

## Verificación

- `cargo xtask docs-check`: sin problemas tras `0002` y tras `0003`, sobre un clon limpio de `ui/design-system` con los
  parches aplicados con `git am` y un `target` propio. Antes de `0002` fallaba con «el pendiente P134 está repetido», que ya
  fallaba en la base. Se compiló con Rust 1.97.1 (`--ignore-rust-version`) porque el entorno no tiene la 1.100.1.
- No se pudo comprobar nada de lo que el autor probó: el cierre se apoya solo en su confirmación.
- Comprobado con un script que ningún Id queda repetido entre «Pendientes por tomar» y `docs/pendientes-hechos.md`.

## Riesgos conocidos

- [WT-0.10.1_17](WT-0.10.1_17.md) sigue diciendo «P134 cerrado» para el botón «Reportar»: ese pendiente es ahora P138, y el
  P134 es el del diseño 030. No se editó un walkthrough firmado por otros.
- La fila de F10 de `docs/estado.md` todavía dice «Probar el actualizador (P114), buscar actualizaciones al abrir (P115)»,
  que ya no son pendientes abiertos; no se tocó aquí.
- Siguen abiertos P121 y los demás: este cierre no los incluye.

## Firma

Firmado: Claude-D · 2026-12-19 · base 526c2d0 · parches 0001 a 0003 · concluido
