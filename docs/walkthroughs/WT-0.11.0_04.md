# WT-0.11.0_04: cierre de la Fase 10

## Contexto

El autor probó la instalación y la actualización de 0.10.1 a 0.11.0 en Windows (con 0.11.0 publicada un momento para que el actualizador la viera) y las correcciones de [WT-0.11.0_03](WT-0.11.0_03.md). Base: `e19afcc` de `master`. Agente: Claude-C.

## Cambios

- `docs/estado.md`: F10 pasa a «Cerrada»; P121 sale de los pendientes abiertos; P141 recoge lo que queda y solo puede hacer el autor.
- `docs/pendientes-hechos.md`: recibe P121, cerrado.
- `docs/frentes-hechos.md`: recibe la fila cerrada más antigua de la tabla de frentes.

## Queda al autor (P141)

Publicar la release de 0.11.0 como la última, y decidir si se publica el borrador de 0.10.1 o se borra. La fila de [WT-0.11.0_01](WT-0.11.0_01.md) sigue diciendo «falta verificar y publicar el borrador»: la verificación ya está hecha, la publicación es P141.

## Verificación

Comprobación local de que los enlaces relativos de los archivos tocados existen y de que cada fila de P# tiene sus cinco columnas. No ejecutado: `cargo xtask docs-check`.
