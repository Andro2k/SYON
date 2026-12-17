# WT-0.10.0_07: un solo término de estado y tablas ordenadas

## Contexto

El autor pidió que lo terminado figure como cerrado y que las tablas sigan un orden. Base: `77813ec`.

## Cambios

- F3, F5, F7 y Transversal pasan a «Cerrada»; F9 y F10 siguen «En curso».
- «Hecho» pasa a «Cerrado» en `AGENTS.md`, `docs/estado.md` y los dos historiales.
- Se corrigen filas desfasadas: F10, P11, P71 (queda «Por probar») y dos frentes antiguos.
- Pendientes ordenados por número; en los frentes, los abiertos primero.
- Los diseños conservan «Implementado», «Aceptado» y «Propuesto»: su índice ya coincide con cada archivo.

## Parches

`0001` reserva, `0002` estados, `0003` orden y `0004` este walkthrough.

## Verificación

Reglas de `docs-check` sobre un clon limpio, compiladas con Rust 1.85. No ejecutado: `cargo xtask verify`, lo ejecuta el autor.

## Riesgos conocidos

Los walkthroughs anteriores conservan sus palabras: son el registro de cada cambio.

## Firma

Firmado: Claude-C · 2026-12-17 · base 77813ec · parches 0001 a 0004 · concluido
