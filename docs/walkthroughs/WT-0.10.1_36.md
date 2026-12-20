# WT-0.10.1_36: desfases de docs/estado.md y repaso de los issues abiertos

## Contexto

El autor pidió corregir lo que quedaba del [issue #47](https://github.com/Andro2k/syon/issues/47) y revisar los issues abiertos del
repositorio. Base: `540addf` (`ui/design-system`).

## Estado del issue #47

De sus seis puntos, cuatro ya estaban corregidos antes de este parche: P117 está en `docs/pendientes-hechos.md` (con P114 cerrado),
el frente de P71 ya no figura, la fila F4 ya cita P41 y P50 como cerrados y P50 está en «hechos». Quedaban la fila F9 (citaba P74, P80
y P92), la fila F10 (citaba P114 y P115) y la fecha de «Última actualización». Los tres se corrigen aquí.

## Cambios

- `docs/estado.md`, fila F9: «Qué falta» pasa a ser el cierre de P65 con el criterio de salida del diseño 016, sección 9 (cada
  pantalla contra el engine real en Ubuntu y `cargo deny` y `cargo machete` en verde en Windows y en Ubuntu). El spike P72 está
  confirmado en Windows y en Linux (WT-0.10.1_29) y las miniaturas P38 están hechas (WT-0.9.0_59).
- `docs/estado.md`, fila F10: «Qué falta» pasa a P116, P121 y, opcional, P125, más la revisión de términos antes de publicar.
- Fecha de la última actualización: 2026-12-20.

## Repaso de los issues abiertos (2026-12-20)

Se leyeron con la API pública de GitHub; **la IA no puede editar issues** (no tiene credenciales), así que lo que sigue queda como
propuesta para el autor.

| Issue | Estado en los documentos | Propuesta |
| --- | --- | --- |
| #34 P41 | Cerrado ([WT-0.10.1_16](WT-0.10.1_16.md)) | Cerrar |
| #36 P72 | Cerrado ([WT-0.10.1_29](WT-0.10.1_29.md)) | Cerrar |
| #47 desfases de `estado.md` | Corregido en este cierre | Cerrar al integrar los parches |
| #49 verificación | Todo cerrado salvo P121 (P117, P118, P122, P124, P126, P128 a P130 y P132 a P134 están en «hechos») | Dejar solo P121 en el texto, o cerrarlo y seguir P121 aparte |
| #48 seguimiento | Lista #34, #36 y #47, ya resueltos | Tachar esas tres |
| #40 P65, #37 P67, #39 P97, #38 P116, #46 términos, #50 P119, #51 P125 | Coinciden con `docs/estado.md` | Sin cambios |

Ningún pendiente abierto de `docs/estado.md` carece de issue: P65, P67, P97, P116, P119, P121 y P125 tienen el suyo (P121 dentro del #49).

## Verificación

`docs-check` y `cargo fmt --all --check`: sin problemas. Solo se tocó documentación.

## Firma

Firmado: Claude-B · 2026-12-20 · base 540addf · parches 0001 a 0003 · completo
