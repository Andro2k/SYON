# WT-0.10.1_16: cierre de P41 (paquete de voz de Windows)

## Contexto

P41 pedía «generar el paquete de Windows con `cargo xtask bundle-tts`». Al revisarlo, la descripción estaba
desfasada: `bundle-tts` no genera nada, solo verifica que `dist/tts` coincide con
[`docs/tts-package-manifest.example.json`](../tts-package-manifest.example.json) (los 8 archivos, con tamaño y SHA-256).
El paquete del modelo lo publica el workflow [`modelo-voz.yml`](../../.github/workflows/modelo-voz.yml) y el instalador lo
descarga de ese release ([diseño 020](../designs/020-distribucion.md), sección 3.1). Base: `7486363` de
`ui/design-system`.

## Cambios

Solo documentación:

- P41 pasa a `docs/pendientes-hechos.md` con la descripción corregida.
- La fila de F4 de `docs/estado.md` ya no dice que P41 y P50 siguen abiertos (P50 se cerró el 2026-12-17).
- El frente cerrado más antiguo pasa a `docs/frentes-hechos.md`, porque la tabla de frentes superaría las 10 filas
  «Cerrado» (regla 11 de `AGENTS.md`).

## Parches

`0001` reserva el frente y P41, y `0002` cierra P41 y añade este walkthrough.

## Verificación

- El release `modelo-voz-supertonic-3-int8-2026-05-11` (preliminar, publicado el 2026-12-14) existe. Se descargaron sus
  8 archivos y su tamaño y SHA-256 coinciden con el manifiesto: es la misma comprobación que hace `bundle-tts`, hecha con
  un script de Python y no con la orden de `xtask`.
- El autor confirmó el 2026-12-19 que el instalador descarga el modelo publicado en su repositorio.
- `cargo xtask docs-check`: sin problemas, sobre un clon limpio de `ui/design-system` con los dos parches aplicados con
  `git am`. Se compiló con Rust 1.97.1 (`--ignore-rust-version`) porque el entorno no tiene la 1.100.1.
- No ejecutados: `arch-check` (no hay cambios de código) y `cargo xtask verify`, que lo ejecuta el autor.

## Riesgos conocidos

- Una versión nueva del modelo exige actualizar el manifiesto y publicar otra etiqueta `modelo-voz-*`; este cierre solo
  vale para `supertonic-3-int8-2026-05-11`.
- Quedan sin tocar dos textos que citan a P50 como pendiente: el comentario de `modelo-voz.yml` y el paso 2 de
  «Preparar una vez» en `docs/desarrollo.md`.

## Firma

Firmado: Claude-D · 2026-12-19 · base 7486363 · parches 0001 y 0002 · concluido
