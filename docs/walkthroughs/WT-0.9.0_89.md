# WT-0.9.0_89: widgets de tiempo (temporizador, cronómetro y reloj)

## Contexto

Primer grupo del [diseño 024](../designs/024-widgets-de-tiempo.md), pedido por el autor con dos imágenes de referencia.

## Cambios por capa

- Adaptador (`syon-overlay-http`): estilos comunes de píldora y tarjeta de reloj en `base.css`; temporizador con
  anillo que se vacía, parpadeo de tres segundos y desvanecido al terminar; cronómetro con una vuelta por minuto; reloj
  de color sólido con AM/PM (`?style=dark` para el negro). `?label=` se muestra sobre la píldora y `?demo=1` enseña
  una cuenta de ejemplo.
- Documentos: diseño 024 y estado.

## Parches

0001 reserva, 0002 diseño, 0003 widgets, 0004 este walkthrough.

## Archivos afectados

`crates/syon-overlay-http/src/pages.rs`, `pages/base.css`, `pages/widgets/{timer,stopwatch,clock}.html`, `docs/`.

## Verificación

- `rustfmt --check` sobre `pages.rs`: correcto.
- Compilación, clippy, pruebas, `docs-check`, `arch-check`, `cargo xtask verify` y OBS: no ejecutado: lo ejecuta el autor.

## Riesgos conocidos

- El reloj ya no escribe «a. m.» y «p. m.» a continuación de la hora, sino AM/PM aparte, y solo con `hours=12`.
- El temporizador, tras terminar, queda escondido hasta que empieza otra cuenta.
- Sin ver en OBS.

## Firma

Firmado: Claude-D · 2026-12-15 · base 511f235 · parches 0001 a 0004 · sin verificar; faltan los otros ocho widgets
