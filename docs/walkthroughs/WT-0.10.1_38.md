
# WT-0.10.1_38: decisiones del autor sobre los pendientes

## Contexto

Tras revisar los pendientes de `docs/estado.md` el 2026-12-20, el autor decidió qué hacer con cada uno. Base: `cd188e9`
(`ui/design-system`). Es un cambio solo de documentación; los frentes de los temas Tokyo (WT-0.10.1_33) y del diálogo de importación
(WT-0.10.1_34) se anotaron en el parche anterior.

## Decisiones

| Id | Decisión del autor | Qué cambia |
| --- | --- | --- |
| P67 | La voz funciona bien: se deja para más adelante | Pasa de «Autor» a «Bloqueado», con la fecha |
| P97 | Se deja para más adelante | Sigue «Bloqueado»; la fila anota la decisión |
| P116 | Se deja para más adelante | Sigue «Bloqueado»; la fila anota la decisión |
| P119 | No es necesario | Pasa a `docs/pendientes-hechos.md` como descartado |
| P125 | Se cancela | Pasa a `docs/pendientes-hechos.md` como descartado; el diseño 029, D5, lo deja anotado |

## Cambios

- `docs/estado.md`: filas P67, P97 y P116 con la decisión; P119 y P125 salen de «Pendientes por tomar»; la fila F10 queda con P121 y la
  revisión de términos antes de publicar, y dice que P116 queda para más adelante; fila nueva en la tabla de frentes, con la rotación de
  la más antigua (WT-0.10.1_28) a `docs/frentes-hechos.md`.
- `docs/pendientes-hechos.md`: P125 y P119 con el estado «Cerrado» y el motivo.
- `docs/designs/029-acerca-de-y-actualizaciones.md`: D5 anota que el autor canceló el canal Estable/Beta.

## Issues de GitHub

La IA no puede editar issues. Propuesta para el autor: cerrar el #50 (P119) y el #51 (P125) como no planeados; los #37 (P67), #38 (P116)
y #39 (P97) siguen abiertos con la decisión de dejarlos para más adelante.

## Verificación

Se comprobó a mano que los enlaces relativos nuevos apuntan a archivos que existen. No se ejecutó `cargo xtask docs-check`: el entorno
de la IA no tiene Rust. Solo se tocó documentación.

## Firma

Firmado: Claude-C · 2026-12-20 · base cd188e9 · parches 0001 y 0002 · completo
