# WT-0.10.1_42: CI exigible en `master` y actions fijadas por SHA

## Contexto

El autor pidió revisar el CI/CD. `master` no tenía protección y los filtros de rutas de `ci.yml` impedían exigir su resultado. Base: `bf09a4a` de `ui/design-system`. Agente: Claude-C.

## Cambios

- `.github/workflows/ci.yml`: arranca siempre en PR y en `master`; el job `cambios` omite `check` si solo cambió documentación u otros archivos que no afectan a la compilación, y `ci-ok` resume el resultado.
- `.github/workflows/*.yml`: actions fijadas por SHA, con la versión en un comentario.
- `docs/desarrollo.md`: tabla de workflows.

## Pendiente del autor

En *Settings → Rules → Rulesets*, crear una regla para `master` que exija pull request, el check `ci-ok` y la rama al día, una vez que estos cambios estén en `master`.

## Verificación

`actionlint` sobre los workflows y prueba local del filtro de `cambios`. No ejecutado: los workflows en GitHub, `cargo xtask docs-check` y `cargo xtask verify`.
