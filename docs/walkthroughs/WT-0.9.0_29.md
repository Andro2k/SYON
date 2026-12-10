# WT-0.9.0_29: workflows separados y sin compilar por cambios de documentación

## Contexto

El autor pidió no ejecutar toda la CI en cada push: un cambio solo de Markdown compilaba y probaba el workspace en
Ubuntu y Windows.

## Cambios

| Archivo | Qué hace | Cuándo corre |
|---------|----------|--------------|
| `.github/workflows/ci.yml` | `cargo xtask verify` en Ubuntu y Windows | Si cambia algo además de Markdown, imágenes, `LICENSE`, `deny.toml`, `dependabot.yml` o los otros workflows |
| `.github/workflows/docs.yml` (nuevo) | `cargo xtask docs-check` | Markdown, imágenes de `.github/images` o `LICENSE` |
| `.github/workflows/audit.yml` (nuevo) | `cargo deny` y `cargo machete` | `Cargo.toml`, `Cargo.lock`, `deny.toml`, `.rs` y cada lunes |

Los tres admiten `workflow_dispatch`. No se ignora `docs/**` porque las pruebas de `xtask` incrustan archivos de esa
carpeta.

## Verificación

- `actionlint` 1.7.7: sin problemas.
- No ejecutado: `cargo xtask docs-check` (sin toolchain de Rust) ni los workflows en GitHub.

## Riesgo

Si una regla de protección de rama exige el check `check`, un pull request solo de documentación quedaría esperándolo.

Agente: Claude-C
