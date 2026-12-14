# WT-0.9.0_79: miniaturas de tema independientes del tema activo

## Contexto

En Ajustes, la franja izquierda de muchas miniaturas salía clara con un tema claro aplicado y oscura con uno
oscuro. Solo los dos temas Rosa Pastel definen `sidebar.background`; para el resto, la miniatura tomaba la del
tema activo.

## Cambios

- `views/settings.rs`: cada miniatura aplica su tema sobre un `Theme` propio con `apply_config`, la misma función
  que usa la aplicación, así que los colores ausentes se calculan igual que al elegirlo.

## Verificación

`cargo fmt --check`, `cargo clippy -p syon-ui --all-targets -- -D warnings` y `cargo xtask docs-check`. La prueba
nueva compila pero no se ejecutó, y no se abrió la interfaz.

Firmado: Claude-C · 2026-12-14 · base 709c905 · parche 0001 · parcial: falta verlo en la app (P104)
