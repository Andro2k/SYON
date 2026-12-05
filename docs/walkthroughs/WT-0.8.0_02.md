# WT-0.8.0_02: unificar la verificación y retirar el prototipo de Kick

## Contexto

El mismo conjunto de comprobaciones vivía en `validar.sh`, en pasos separados de CI y en varias listas de documentación. `prototypes/kick-console` ya había servido para migrar Kick a los crates y ya no se usaba.

## Cambios por capa

**Herramientas:** `cargo xtask verify` ejecuta formato, compilación, Clippy y pruebas, y luego verifica documentación y arquitectura. Las salidas de Cargo se capturan: los éxitos producen una línea y los fallos muestran el código y hasta ocho líneas de diagnóstico. Se detiene ante el primer fallo.

**CI:** el job de compilación y pruebas en Windows y Ubuntu llama al mismo comando después de preparar Sherpa-ONNX. La auditoría con `cargo-deny` y `cargo-machete` permanece en el job separado.

**Limpieza y documentación:** se retiraron `validar.sh` y `prototypes/kick-console`, junto con la configuración y referencias operativas exclusivas del prototipo. README, AGENTS.md y docs/estado.md apuntan al comando nuevo. ADR-0003, ADR-0033 y el README de Kick reflejan que la migración terminó. Las menciones históricas se conservaron.

## Parches

1. `0001-reservar-frente-verificacion.patch`: reserva P58 y WT-0.8.0_02 en `docs/estado.md`.
2. `0002-unificar-verificacion-y-retirar-prototipo.patch`: implementación, limpieza, documentación y walkthrough.

## Archivos afectados

- `xtask/src/main.rs` y `xtask/src/verify.rs`.
- `.github/workflows/ci.yml`, `Cargo.toml`, `deny.toml`, `.gitignore` y eliminación de `validar.sh` y `prototypes/kick-console/`.
- `README.md`, `AGENTS.md`, `docs/deps.md`, `docs/estado.md`, `docs/designs/007-identidad-propia-de-kick.md`, `docs/designs/015-verificacion-y-limpieza-del-prototipo.md`, `docs/designs/README.md` y este walkthrough.
- `docs/superpowers/plans/2026-12-05-verificacion-workspace.md`.

## Verificación ejecutada

- `cargo test -p xtask verify::tests --offline --locked`: 2 aprobadas, 0 fallidas.
- `cargo xtask verify`: los seis pasos terminaron correctamente (`fmt`, `check`, `clippy`, `test`, `docs-check`, `arch-check`).
- `cargo test --workspace --locked -j 1 --quiet`: 882 aprobadas en 53 binarios, 0 fallidas.
- `cargo machete .`: sin dependencias sin usar.
- `cargo deny --manifest-path Cargo.toml --all-features --log-level warn check`: la ruta predeterminada no pudo crear el lock de su base de avisos en el perfil de usuario (solo lectura). Repetido sin red con una copia de `deny.toml` y la base en `target/local-deny/`: pasó (`advisories`, `bans`, `licenses`, `sources`); avisó de versiones duplicadas ya permitidas como warning por `deny.toml`.
- `git diff --check`: correcto. La verificación YAML y la CI remota no se ejecutaron.
- CI remota: no ejecutada desde este entorno.

## Riesgos conocidos

- La auditoría depende de que estén instalados `cargo-deny` y `cargo-machete`; CI los instala en su job específico.
- La primera ejecución de `cargo test --workspace --locked` en paralelo con las auditorías agotó el archivo de paginación de Windows (error 1455). La ejecución serial con `-j 1` pasó; `cargo xtask verify` también pasó completo ejecutado sin concurrencia.
- `git pull` quedó cancelado; `git status` mostraba `master` alineada con su referencia local `origin/master`, pero no se actualizó esa referencia durante esta tarea.

## Firma

Firmado: Codex-V · 2026-12-05 · base a250786 · parches 0001 a 0002 · concluido
