# WT-0.10.1_43: nombres de los workflows

## Contexto

El autor pidió nombres más profesionales en la pestaña Actions. Agente: Claude-C.

## Cambios

Solo el campo `name` de `.github/workflows/{ci,release,audit,docs,modelo-voz}.yml`. Los nombres de archivo y los ids de los jobs no cambian, así que `ci-ok` sigue siendo el check a exigir y xtask sigue leyendo los mismos archivos.

## Verificación

`actionlint` sobre los workflows. No ejecutado: los workflows en GitHub.
