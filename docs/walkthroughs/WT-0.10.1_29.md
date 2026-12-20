# WT-0.10.1_29: cierre de P72 (puerta del spike de F9)

## Contexto

El autor indicó el 2026-12-20 que probó lo que le faltaba del spike del [diseño 016](../designs/016-interfaz-gpui-kit.md) (sección 6)
tanto en Windows como en Linux y que funciona: pegar, mover el cursor, seleccionar y deshacer, **Enviar**, el botón de overlays y
el tamaño de `cargo build --release -p syon`. Con eso la puerta de decisión queda superada y se sigue con GPUI Kit (D1 a D9 del
diseño 016 y [ADR-0036](../adr/0036-gpui-kit-para-la-interfaz.md), aceptados el 2026-12-06). Base: `2f95ca0` de `ui/design-system`.

## Cambios por capa

- **`docs/estado.md`:** sale de «Pendientes por tomar» la fila de P72 y la fila de F9 deja de nombrar la puerta del spike entre lo que
  falta.
- **`docs/pendientes-hechos.md`:** P72 entra en «Cerrado», con «Confirmado por el autor el 2026-12-20».
- **`docs/designs/016-interfaz-gpui-kit.md`:** el estado y el parche 3 del plan dicen que el autor superó la puerta en Windows y Linux.
  El diseño sigue `Aceptado` porque su plan (parches 5 a 13) no está completo: lo que falta es P65.
- **`docs/frentes-hechos.md`:** pasa la fila cerrada más antigua, porque la tabla de frentes superaría las 10 filas «Cerrado»
  (regla 11 de `AGENTS.md`).

## Parches

`0001` reserva el frente y P72, y `0002` cierra y añade este walkthrough.

## Archivos afectados

`docs/estado.md`, `docs/frentes-hechos.md`, `docs/pendientes-hechos.md`, `docs/designs/016-interfaz-gpui-kit.md` y este walkthrough.

## Verificación

Solo documentación; no se tocó código. La comprobación funcional la hizo el autor en Windows y en Linux. `cargo xtask docs-check` no
se ejecutó en el entorno de la IA.

## Pendiente

Nada de P72. Sigue P65 (el cierre del plan de F9).

## Firma

Firmado: Claude-C · 2026-12-20 · base 2f95ca0 · parches 0001 y 0002 · completo
