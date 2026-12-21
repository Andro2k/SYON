# WT-0.10.1_37: cierre de la fase F9

## Contexto

El autor confirmó el 2026-12-20 que cada pantalla funciona contra el engine real en Ubuntu y que el resto del criterio de
salida del [diseño 016](../designs/016-interfaz-gpui-kit.md) (sección 9) ya estaba resuelto, y pidió cerrar la fase. Base:
`d94652d`.

## Cambios por capa

- **Documentación:** P65 pasa a `docs/pendientes-hechos.md` como «Cerrado»; la fila de F9 en `docs/estado.md` pasa a
  «Cerrada» con «Nada» por hacer; el `README.md` dice que la interfaz está cerrada y la distribución sigue en curso.
- **Frentes:** el frente de este cierre queda «Cerrado» y el más antiguo de la tabla pasa a `docs/frentes-hechos.md`.
- No se toca código.

## Qué queda abierto

Nada de F9. Lo que sigue es de F10: P121 (ver en pantalla el botón y los avisos de actualización, hace falta publicar una
versión mayor), P116 (Twitch como cliente público, bloqueado), P119 y P125 (opcionales).

## Verificación ejecutada

- No ejecutado: `docs-check` (sin toolchain de Rust en el entorno); lo ejecuta el autor.

## Firma

Firmado: Claude-D · 2026-12-20 · base d94652d · concluido
