# WT-0.10.1_07: cierre de los pendientes que el autor probó

## Contexto

El autor comprobó en la app el 2026-12-18 los pendientes que estaban «Por probar» y funcionan: P11 y P71 (identidad de
Kick al iniciar sesión con otra cuenta con SYON abierto), P101 a P105, P111 y P112 (música, disposición, widgets, temas,
Panel y arranque) y P109 y P110 (velocidad de la voz y motores de Windows y Edge). Base: `362060f`.

## Cambios por capa

- **`docs/estado.md`:** salen de «Pendientes por tomar» las 11 filas; la fila del frente del parche 7 del diseño 016 pasa a
  «Cerrado» con [WT-0.9.0_07](WT-0.9.0_07.md); la fila de F9 deja de nombrar a P71.
- **`docs/pendientes-hechos.md`:** las 11 filas entran en «Cerrado», de la de Id más alto a la más bajo, con «Confirmado por el
  autor el 2026-12-18» en lugar del «falta probarlo». P11 remite a P71 y a la pantalla de conexiones
  ([WT-0.9.0_100](WT-0.9.0_100.md)).
- **`docs/frentes-hechos.md`:** pasan las filas cerradas más antiguas, que superaban las 10 de la tabla de frentes.

## Parches

0001 reserva el frente y 0002 este cierre.

## Archivos afectados

`docs/estado.md`, `docs/pendientes-hechos.md`, `docs/frentes-hechos.md` y este walkthrough.

## Verificación

- Solo documentación; `xtask docs-check` no se ejecutó: el entorno de este trabajo no tiene la cadena de Rust.
- Comprobado a mano que ningún Id queda en las dos tablas y que solo queda una fila «Por probar» (P118, del autor).

## Riesgos conocidos

- Los ajustes recientes sobre lo mismo (por ejemplo la rejilla de Música o el reproductor del Panel) siguen con «falta
  compilar y probar» en sus propias filas de frentes: no entran en este cierre.

## Firma

Firmado: Claude-C · 2026-12-18 · base 362060f · concluido
